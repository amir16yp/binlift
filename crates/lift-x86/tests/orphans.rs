//! The report on code that nothing is known to lead to, on a program with
//! such code planted in it.

use lift_analysis::orphans::{find, Import, Imports, Kind, Verdict};
use lift_analysis::Options;
use lift_core::*;
use lift_x86::{Level, MODE_32, X86};
use std::ops::Range;

struct Bare;

impl Platform for Bare {
    fn cycles(&self, _: CodeAddr, _: u32) -> u32 {
        1
    }
    fn extract_assets(&self, _: &Image, _: &[Range<u64>]) -> Vec<Asset> {
        vec![]
    }
}

const CODE: u32 = 0x40_1000;
const DATA: u32 = 0x40_2000;
/// Where the program reads an imported function from.
const SLOT: u32 = DATA + 0x40;

const HELPER: u32 = CODE + 0x40;
/// Called with an address that the program works out from an argument.
const BY_ARGUMENT: u32 = CODE + 0x60;
/// Called with one worked out from what an import returns.
const BY_RESULT: u32 = CODE + 0x80;
/// Two functions, of which a table in data names the first.
const NAMED: u32 = CODE + 0xa0;
const CALLED_BY_NAMED: u32 = CODE + 0xc0;
/// Calls known code, and nothing calls it.
const DEAD: u32 = CODE + 0xe0;
const TEXT: u32 = CODE + 0x100;

/// `call` from the instruction at `at`.
fn call(at: u32, to: u32) -> Vec<u8> {
    [&[0xe8][..], &to.wrapping_sub(at + 5).to_le_bytes()].concat()
}

fn image() -> Image {
    let mut code = vec![0xcc; 0x140];
    let mut put = |at: u32, bytes: &[u8]| code[(at - CODE) as usize..][..bytes.len()].copy_from_slice(bytes);
    // push BY_ARGUMENT - 0x100; call HELPER; add esp, 4; call [SLOT];
    // add eax, BY_RESULT - 0x30; call eax; ret
    let mut main = vec![0x68];
    main.extend((BY_ARGUMENT - 0x100).to_le_bytes());
    main.extend(call(CODE + 5, HELPER));
    main.extend([0x83, 0xc4, 4, 0xff, 0x15]);
    main.extend(SLOT.to_le_bytes());
    main.push(0x05);
    main.extend((BY_RESULT - 0x30).to_le_bytes());
    main.extend([0xff, 0xd0, 0xc3]);
    put(CODE, &main);
    // mov eax, [esp+4]; add eax, 0x100; call eax; ret
    put(HELPER, &[0x8b, 0x44, 0x24, 4, 0x05, 0, 1, 0, 0, 0xff, 0xd0, 0xc3]);
    // mov eax, n; ret
    put(BY_ARGUMENT, &[0xb8, 1, 0, 0, 0, 0xc3]);
    put(BY_RESULT, &[0xb8, 2, 0, 0, 0, 0xc3]);
    // push esi; call; pop esi; ret
    put(NAMED, &[vec![0x56], call(NAMED + 1, CALLED_BY_NAMED), vec![0x5e, 0xc3]].concat());
    put(CALLED_BY_NAMED, &[0xb8, 3, 0, 0, 0, 0xc3]);
    // push ebp; mov ebp, esp; call; pop ebp; ret
    put(DEAD, &[vec![0x55, 0x8b, 0xec], call(DEAD + 3, HELPER), vec![0x5d, 0xc3]].concat());
    put(TEXT, b"This is only a message, and not code.\0");
    let mut data = vec![0; 0x44];
    data[..8].copy_from_slice(&[NAMED.to_le_bytes(), CODE.to_le_bytes()].concat());
    let segment =
        |name: &str, addr, bytes, executable| Segment { name: name.into(), addr, bytes, executable, read_only: true };
    Image {
        format: "PE",
        isa: Isa::X86,
        platform: PlatformId::Generic,
        title: String::new(),
        segments: vec![segment(".text", CODE as u64, code, true), segment(".rdata", DATA as u64, data, false)],
        volatile: vec![],
        banking: None,
        entry: CodeAddr::new(CODE as u64, MODE_32),
        functions: vec![],
    }
}

#[test]
fn planted_orphans_get_the_verdict_they_deserve() {
    let imports = Imports::from([(SLOT as u64, Import { returns: vec![0x30], ..Default::default() })]);
    // Without the pointer scan, the table in data is left for the report.
    let options = Options { scan_pointers: false, ..Default::default() };
    let report = find(&X86::new(Level::Skylake, MODE_32), &Bare, &image(), &options, &imports);
    let text = report.text(20);
    let island = |at: u32| report.islands.iter().find(|i| i.functions.iter().any(|f| f.addr == u64::from(at)));
    let verdict = |at: u32| island(at).map(|i| i.verdict);

    for at in [BY_ARGUMENT, BY_RESULT] {
        assert_eq!(verdict(at), Some(Verdict::Linked), "{at:#x}\n{text}");
        assert!(island(at).unwrap().references.iter().any(|r| r.kind == Kind::Computed), "{text}");
    }
    assert_eq!(report.only_on_paths, 2, "{text}");
    assert_eq!(verdict(NAMED), Some(Verdict::Linked), "{text}");
    assert_eq!(island(NAMED).unwrap().functions.len(), 2, "{text}");
    assert_eq!(verdict(DEAD), Some(Verdict::Unlinked), "{text}");
    // What reads as text is never taken to be code that something leads to.
    let in_text = |i: &&lift_analysis::orphans::Island| i.functions.iter().any(|f| f.addr >= u64::from(TEXT));
    assert!(report.islands.iter().filter(in_text).all(|i| i.verdict == Verdict::Unlinked), "{text}");
    // Every unexplained byte is given to one class.
    let mapped: u64 = report.map.iter().map(|(r, _)| r.end - r.start).sum();
    assert_eq!(mapped, report.unexplained, "{text}");
}

/// Data can read as prefixes up to past the longest an instruction may be.
#[test]
fn too_long_an_instruction_is_undefined() {
    let mut bytes = vec![0x2e; 14];
    bytes.extend([0x80, 0x3d, 0, 0, 0, 0, 0]);
    let mut code = image();
    code.segments[0].bytes[..bytes.len()].copy_from_slice(&bytes);
    let arch = X86::new(Level::Skylake, MODE_32);
    let i = arch.lift(&code, CodeAddr::new(CODE as u64, MODE_32)).unwrap();
    assert!(arch.is_undefined(&i));
}
