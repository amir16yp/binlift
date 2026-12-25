//! The pipeline: detect, load, discover, optionally transform, emit, build.

pub mod build;
mod interpret;
pub mod output;
pub mod registry;

pub use interpret::interpret;

use anyhow::{bail, Context as _, Result};
use lift_analysis::transform::Context;
use lift_analysis::{discover, Options, Transform, TRANSFORMS};
use lift_core::{Architecture, Asset, Image, Platform, Program};
use std::ops::Range;

/// Everything known about a lifted executable.
pub struct Lifted {
    pub image: Image,
    pub arch: &'static dyn Architecture,
    pub platform: &'static dyn Platform,
    pub program: Program,
    /// Name and number of rewritten sites of each transform that ran.
    pub applied: Vec<(&'static str, usize)>,
    /// Parts of the image not identified as code or its tables.
    pub data: Vec<Range<u64>>,
    pub assets: Vec<Asset>,
}

/// Parse a transform list: `all`, or names separated by commas.
pub fn select_transforms(spec: &str) -> Result<Vec<&'static dyn Transform>> {
    if spec == "all" {
        return Ok(TRANSFORMS.to_vec());
    }
    let mut out = Vec::new();
    for name in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let known = || TRANSFORMS.iter().map(|t| t.name()).collect::<Vec<_>>().join(", ");
        let t = TRANSFORMS.iter().find(|t| t.name() == name);
        out.push(*t.with_context(|| format!("unknown transform {name:?}; available: all, {}", known()))?);
    }
    // Run in the canonical order, whatever order was given.
    out.sort_by_key(|t| TRANSFORMS.iter().position(|x| x.name() == t.name()));
    Ok(out)
}

pub fn lift(bytes: &[u8], options: &Options, transforms: &[&'static dyn Transform]) -> Result<Lifted> {
    let image = registry::load(bytes)?;
    let Some(arch) = registry::architecture(image.isa) else {
        bail!("no instruction set crate for {} yet", image.isa);
    };
    let platform = registry::platform(image.platform);
    let mut program = discover(arch, platform, &image, options);
    let data = data_ranges(&image, &program);
    let assets = platform.extract_assets(&image, &data);

    let cx = Context { arch, image: &image };
    let applied = transforms.iter().map(|t| (t.name(), t.run(&mut program, &cx))).collect();
    Ok(Lifted { image, arch, platform, program, applied, data, assets })
}

fn data_ranges(image: &Image, p: &Program) -> Vec<Range<u64>> {
    let mut code = p.code_ranges();
    code.extend(p.literal_pools.iter().cloned());
    code.extend(p.jump_tables.iter().flat_map(|t| t.data.clone()));
    let code = lift_core::program::merge(code);
    let mut out = Vec::new();
    for s in &image.segments {
        let mut at = s.range().start;
        for c in code.iter().filter(|c| c.end > s.range().start && c.start < s.range().end) {
            if c.start > at {
                out.push(at..c.start);
            }
            at = at.max(c.end);
        }
        if at < s.range().end {
            out.push(at..s.range().end);
        }
    }
    out
}

impl Lifted {
    /// LLVM modules; the first holds the entry point.
    pub fn llvm(&self) -> Vec<String> {
        lift_llvm::Emitter::new(self.arch, self.platform, &self.image, &self.program).code()
    }
}
