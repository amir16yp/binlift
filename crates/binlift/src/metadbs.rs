//! The databases about known programs, in `metadbs`: `symbols/` with names (see
//! [`crate::symbols`]), and `build-args.json` with the arguments that programs
//! are built with.

use anyhow::{Context as _, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where `metadbs` may be: in the current directory and beside binlift.
pub fn places() -> impl Iterator<Item = PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("metadbs")));
    [Some(PathBuf::from("metadbs")), beside].into_iter().flatten()
}

/// What is known about building one program.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildArgs {
    pub name: String,
    /// Arguments that go with `--web`, as on the command line.
    #[serde(default)]
    pub web: Vec<String>,
}

/// The hash that names a program in `build-args.json`: that of the file as it is.
pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The entry of the program `bytes` in the first `build-args.json` there is.
pub fn build_args(bytes: &[u8]) -> Result<Option<BuildArgs>> {
    let Some(path) = places().map(|d| d.join("build-args.json")).find(|p| p.is_file()) else { return Ok(None) };
    Ok(read(&path)?.remove(&sha256(bytes)))
}

fn read(path: &Path) -> Result<BTreeMap<String, BuildArgs>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("in {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_build_args_are_well_formed() {
        let all = read(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../metadbs/build-args.json"))).unwrap();
        assert!(!all.is_empty());
        for (hash, entry) in all {
            let hexadecimal = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
            assert!(hash.len() == 64 && hash.bytes().all(hexadecimal), "{}: {hash}", entry.name);
        }
    }

    #[test]
    fn hashes_are_those_of_sha256sum() {
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
