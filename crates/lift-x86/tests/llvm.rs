//! The LLVM IR emitted for every instruction is accepted by clang.

use lift_analysis::{discover, Options};
use lift_core::*;
use lift_x86::insn::Op;
use lift_x86::{decode, Level, X86};
use std::collections::BTreeSet;
use std::ops::Range;
use std::process::Command;

struct Bare;

impl Platform for Bare {
    fn cycles(&self, _: CodeAddr, _: u32) -> u32 {
        1
    }
    fn extract_assets(&self, _: &Image, _: &[Range<u64>]) -> Vec<Asset> {
        vec![]
    }
}

const BASE: u64 = 0x1_0000;

fn image(bytes: Vec<u8>, entry: CodeAddr, isa: Isa) -> Image {
    Image {
        format: "test",
        isa,
        platform: PlatformId::Generic,
        title: String::new(),
        segments: vec![Segment { name: "code".into(), addr: BASE, bytes, executable: true, read_only: true }],
        volatile: vec![],
        banking: None,
        entry,
        functions: vec![],
    }
}

/// One instance of every distinct instruction, each followed by `RET`, and
/// where each one starts.
fn corpus(mode: u8) -> (Vec<u8>, Vec<CodeAddr>) {
    // What comes before the opcode, `true` marking the two-byte map.
    let mut prefixes: Vec<Vec<u8>> = Vec::new();
    for prefix in [&[] as &[u8], &[0x66], &[0x67], &[0xf2], &[0xf3], &[0x48]] {
        prefixes.push(prefix.to_vec());
        prefixes.push([prefix, &[0x0f]].concat());
    }
    for legacy in [&[0x66], &[0xf2], &[0xf3]] {
        for map in [0x38, 0x3a] {
            prefixes.push([&legacy[..], &[0x0f, map]].concat());
        }
    }
    prefixes.push(vec![0x0f, 0x38]);
    for map in 1..=3u8 {
        for low in 0..16u8 {
            for vvvv in [0b1111, 0b1101] {
                prefixes.push(vec![0xc4, 0xe0 | map, (low & 8) << 4 | vvvv << 3 | (low & 7)]);
            }
        }
    }
    let mut seen = BTreeSet::new();
    let (mut bytes, mut entries) = (Vec::new(), Vec::new());
    for prefix in prefixes {
        for opcode in 0..=255u8 {
            for reg in 0..8 {
                // Memory, a register, and a SIB byte, which gathers need.
                for modrm in [0x03, 0x05, 0xc1, 0x04] {
                    let mut code = prefix.clone();
                    code.extend([opcode, modrm | reg << 3]);
                    code.extend([0x03; 14]);
                    let image = image(code.clone(), CodeAddr::new(BASE, mode), Isa::X86);
                    let Some(i) = decode(Level::Skylake, &image, BASE, mode) else { continue };
                    if i.op == Op::Undefined {
                        continue;
                    }
                    let key = format!("{} {} {} {:?}", i.opcode, i.width, i.vex, i.args().collect::<Vec<_>>());
                    let kind = prefix.first().copied().unwrap_or(0);
                    if !seen.insert((i.op.name(), kind, i.vl, key)) {
                        continue;
                    }
                    entries.push(CodeAddr::new(BASE + bytes.len() as u64, mode));
                    bytes.extend(&code[..i.len as usize]);
                    bytes.push(0xc3);
                }
            }
        }
    }
    (bytes, entries)
}

#[test]
fn clang_accepts_every_instruction() {
    if Command::new("clang").arg("--version").output().is_err() {
        eprintln!("clang not found, skipping");
        return;
    }
    let dir = std::env::temp_dir().join(format!("lift-x86-llvm-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for mode in 0..4 {
        let cpu = X86::new(Level::Skylake, mode);
        let (bytes, entries) = corpus(mode);
        assert!(entries.len() > 1000);
        let image = image(bytes, entries[0], cpu.isa());
        let options = Options { entries, scan_pointers: false, ..Options::default() };
        let program = discover(&cpu, &Bare, &image, &options);
        let modules = lift_llvm::Emitter::new(&cpu, &Bare, &image, &program).code();
        for (n, module) in modules.iter().enumerate() {
            let source = dir.join(format!("mode{mode}_{n}.ll"));
            std::fs::write(&source, module).unwrap();
            let out = Command::new("clang")
                .args(["-c", "-Wno-override-module", "-o"])
                .arg(source.with_extension("o"))
                .arg(&source)
                .output()
                .unwrap();
            assert!(out.status.success(), "{}: {}", source.display(), String::from_utf8_lossy(&out.stderr));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
