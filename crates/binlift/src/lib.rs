//! The pipeline: detect, load, observe if necessary, discover, optionally transform, emit, build.

pub mod build;
pub mod disc;
mod facts;
mod interpret;
mod nasm;
mod observe;
pub mod output;
mod overlays;
pub mod rebuild;
pub mod registry;

pub use interpret::interpret;
pub use overlays::Overlay;

use anyhow::{bail, Context as _, Result};
use lift_analysis::transform::Context;
use lift_analysis::{discover, Options, Transform, TRANSFORMS};
use lift_core::{Architecture, Asset, CodeAddr, Image, Platform, Program};
use std::ops::Range;

/// Everything known about a lifted executable.
pub struct Lifted {
    pub image: Image,
    pub arch: &'static dyn Architecture,
    pub platform: &'static dyn Platform,
    pub program: Program,
    /// Code that the program loads while running.
    pub overlays: Vec<Overlay>,
    /// Name and number of rewritten sites of each transform that ran.
    pub applied: Vec<(&'static str, usize)>,
    /// What transforms found, by transform.
    pub reports: Vec<(&'static str, String)>,
    /// Parts of the image not identified as code or its tables.
    pub data: Vec<Range<u64>>,
    pub assets: Vec<Asset>,
}

/// Parse a transform list: `all`, or names separated by commas.
pub fn select_transforms(spec: &str) -> Result<Vec<&'static dyn Transform>> {
    if spec == "all" {
        return Ok(TRANSFORMS.iter().copied().filter(|t| !t.experimental()).collect());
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
    lift_with(bytes, options, transforms, None)
}

/// [lift], naming the PDB of a Windows program whose own record of it is
/// out of date.
pub fn lift_with(
    bytes: &[u8],
    options: &Options,
    transforms: &[&'static dyn Transform],
    pdb: Option<&std::path::Path>,
) -> Result<Lifted> {
    let mut image = registry::load(bytes)?;
    let Some(arch) = registry::architecture(image.isa) else {
        bail!("no instruction set crate for {} yet", image.isa);
    };
    let platform = registry::platform(image.platform);
    let mut options = options.clone();
    let loaded = observe::add_code(&mut image, arch, platform, &options)?;
    options.entries.extend(loaded);
    let overlays = overlays::add(&mut image, arch, platform, &mut options);
    let mut program = discover(arch, platform, &image, &options);
    let data = data_ranges(&image, &program);
    let assets = platform.extract_assets(&image, &data);

    // Only the pointer analysis uses these, and gathering them takes a while.
    let facts = transforms
        .iter()
        .any(|t| t.name() == "find-pointers")
        .then(|| facts::gather(bytes, pdb))
        .flatten()
        .unwrap_or_default();
    let cx = Context { arch, image: &image, facts: &facts };
    let applied = transforms.iter().map(|t| (t.name(), t.run(&mut program, &cx))).collect();
    let reports = transforms.iter().filter_map(|t| Some((t.name(), t.report(&program, &cx)?))).collect();
    Ok(Lifted { image, arch, platform, program, overlays, applied, reports, data, assets })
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
        let mut emitter = lift_llvm::Emitter::new(self.arch, self.platform, &self.image, &self.program);
        for o in &self.overlays {
            emitter.overlay(&o.image, &o.program);
        }
        emitter.code()    }
}
