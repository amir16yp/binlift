//! Functions of Windows programs that only a table of pointers in data leads to.

use lift_analysis::{discover, Options};
use lift_core::*;
use lift_x86::{Level, MODE_32, MODE_64, X86};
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
/// Where the function is, after `code_before` and the start of the program.
const FUNCTION: u32 = CODE + 0x30;

/// Whether a function is found that a table of virtual functions points at and
/// that comes right after these bytes.
fn found_after(before: &[u8]) -> bool {
    // RET, then what no instruction leads to.
    found(&[0xc3], before, &[CODE, FUNCTION, CODE])
}

/// Whether the function is found in a program that begins with `start`, with
/// `before` just before the function, and has these words of data.
fn found(start: &[u8], before: &[u8], data: &[u32]) -> bool {
    let mut code = start.to_vec();
    code.resize(0x30 - before.len(), 0xcc);
    code.extend(before);
    // PUSH ESI; MOV ESI, ECX; MOV EAX, ESI; POP ESI; RET 4
    code.extend([0x56, 0x8b, 0xf1, 0x8b, 0xc6, 0x5e, 0xc2, 4, 0]);
    let table = data.iter().flat_map(|a| a.to_le_bytes()).collect();
    let segment =
        |name: &str, addr, bytes, executable| Segment { name: name.into(), addr, bytes, executable, read_only: true };
    let image = Image {
        format: "PE",
        isa: Isa::X86,
        platform: PlatformId::Generic,
        title: String::new(),
        segments: vec![segment(".text", CODE as u64, code, true), segment(".rdata", DATA as u64, table, false)],
        volatile: vec![],
        banking: None,
        entry: CodeAddr::new(CODE as u64, MODE_32),
        functions: vec![],
    };
    // Guessing would hide what the table is good for.
    let options = Options { sweep: false, ..Default::default() };
    let p = discover(&X86::new(Level::Skylake, MODE_32), &Bare, &image, &options);
    p.functions.contains_key(&CodeAddr::new(FUNCTION as u64, MODE_32))
}

/// The table of addresses of a switch, and what picks from it.
fn switch(picks: &[u8]) -> Vec<u8> {
    let cases = [CODE, CODE, CODE].iter().flat_map(|a| a.to_le_bytes());
    cases.chain(picks.iter().copied()).collect()
}

#[test]
fn function_after_the_tables_of_a_switch() {
    assert!(found_after(&switch(&[])));
    // As in San Andreas at 0x637f60, whose picks end on the boundary.
    assert!(found_after(&switch(&[0, 4, 4, 4, 4, 4, 4, 4, 4, 1, 2, 3])));
    assert!(found_after(&switch(&[0, 1, 1, 2, 0])));
}

#[test]
fn small_numbers_alone_do_not_set_a_function_off() {
    assert!(!found_after(&[0x68, 0, 4, 4, 1, 2, 3]));
}

/// RET 4, which ends the function before.
const RETURN: [u8; 3] = [0xc2, 4, 0];

#[test]
fn short_table_that_code_takes_the_address_of() {
    // MOV DWORD PTR [ECX], DATA + 4; RET, as constructors do.
    let mut start = vec![0xc7, 1];
    start.extend((DATA + 4).to_le_bytes());
    start.push(0xc3);
    // The word before the table leads to the type's name.
    let data = [DATA, FUNCTION, 0x6e6b_6e55];
    assert!(found(&start, &RETURN, &data));
    assert!(!found(&[0xc3], &RETURN, &data));
    // Not after a return, it may be a number that looks like an address.
    assert!(!found(&start, &[0x8b, 0xc6], &data));
}

#[test]
fn what_cleans_up_after_exceptions() {
    // The number of the block around a `__try`, its filter and its handler.
    assert!(found(&[0xc3], &RETURN, &[u32::MAX, CODE, FUNCTION]));
    assert!(found(&[0xc3], &RETURN, &[3, 0, FUNCTION]));
    // From Visual C++ 2005 on.
    assert!(found(&[0xc3], &RETURN, &[-2i32 as u32, CODE, FUNCTION]));
    assert!(!found(&[0xc3], &RETURN, &[0x3f80_0000, FUNCTION, 0x3f80_0000]));

    // C++ exceptions, whatever is before the function.
    let before = [0x8b, 0xc6];
    for version in 0x1993_0520..=0x1993_0522 {
        // One state: the one to go to next, and what to run.
        let unwind = [version, 1, DATA + 20, 0, 0, u32::MAX, FUNCTION];
        assert!(found(&[0xc3], &before, &unwind));
        // One `try` with one `catch`, whose object is at EBP - 0x20.
        let catch = [version, 0, 0, 1, DATA + 20, 0, 0, 1, 1, DATA + 40, 0, 0, -0x20i32 as u32, FUNCTION];
        assert!(found(&[0xc3], &before, &catch));
    }
    assert!(!found(&[0xc3], &before, &[0x1993_0523, 1, DATA + 20, 0, 0, u32::MAX, FUNCTION]));
}

#[test]
fn function_on_a_boundary_after_a_jump_or_call() {
    // JMP and CALL to CODE, from just before the function.
    let by = CODE.wrapping_sub(FUNCTION).to_le_bytes();
    for opcode in [0xe9, 0xe8] {
        assert!(found_after(&[&[opcode], &by[..]].concat()));
        assert!(!found_after(&[opcode, 0, 0, 0, 0x70]));
    }
    assert!(found_after(&[0xff, 0xe0])); // JMP EAX
    assert!(found_after(&[0xff, 0x60, 0x10])); // JMP [EAX + 0x10]
    assert!(found_after(&[0xff, 0xa0, 0, 1, 0, 0])); // JMP [EAX + 0x100]
    assert!(found_after(&[0xff, 0x25, 0, 0x20, 0x40, 0])); // JMP [DATA]
    assert!(!found_after(&[0x8b, 0xc6])); // MOV EAX, ESI
}

#[test]
fn function_after_long_padding() {
    // What GCC and Clang fill up with, by their versions and the processor.
    let fillers: [&[u8]; 9] = [
        &[0x66, 0x90],
        &[0x8d, 0x76, 0],
        &[0x8d, 0x74, 0x26, 0],
        &[0x8d, 0xb6, 0, 0, 0, 0],
        &[0x8d, 0xb4, 0x26, 0, 0, 0, 0],
        &[0x8d, 0xbc, 0x27, 0, 0, 0, 0],
        &[0x0f, 0x1f, 0x40, 0],
        &[0x0f, 0x1f, 0x80, 0, 0, 0, 0],
        &[0x66, 0x2e, 0x0f, 0x1f, 0x84, 0, 0, 0, 0, 0],
    ];
    for filler in fillers {
        assert!(found_after(&[&[0xc3], filler].concat()), "{filler:x?}");
    }
    assert!(!found_after(&[0x8d, 0x86, 0, 0, 0, 0])); // LEA EAX, [ESI]
}

/// Whether what is at `address` is found in a program with these segments.
fn found_at(mode: u8, code: (u64, Vec<u8>), data: (u64, Vec<u8>), address: u64) -> bool {
    let segment =
        |name: &str, (addr, bytes), executable| Segment { name: name.into(), addr, bytes, executable, read_only: true };
    let entry = CodeAddr::new(code.0 + 0x20, mode);
    let headers = segment("headers", ((code.0 - 0x1000), vec![0; 0x400]), false);
    let image = Image {
        format: "PE",
        isa: if mode == MODE_64 { Isa::X86_64 } else { Isa::X86 },
        platform: PlatformId::Generic,
        title: String::new(),
        segments: vec![headers, segment(".text", code, true), segment(".rdata", data, false)],
        volatile: vec![],
        banking: None,
        entry,
        functions: vec![],
    };
    let options = Options { sweep: false, ..Default::default() };
    let p = discover(&X86::new(Level::Skylake, mode), &Bare, &image, &options);
    p.functions.contains_key(&CodeAddr::new(address, mode))
}

/// LEA EAX, [RCX + 1] and RET, or in 32-bit code of ECX.
const LEAF: [u8; 4] = [0x8d, 0x41, 1, 0xc3];

#[test]
fn virtual_functions_of_64_bits() {
    let base = 0x1_4000_1000u64;
    // The first function has nothing before it. The next ones are packed, as
    // with /O1, with or without INT3 between them.
    let mut code = LEAF.to_vec();
    code.extend(LEAF);
    code.push(0xcc);
    code.extend(LEAF);
    code.resize(0x20, 0xcc);
    code.push(0xc3);
    let table: Vec<u8> = [0, 4, 9].iter().flat_map(|n| (base + n).to_le_bytes()).collect();
    for n in [0, 4, 9] {
        assert!(found_at(MODE_64, (base, code.clone()), (base + 0x1000, table.clone()), base + n), "{n}");
    }
    assert!(!found_at(MODE_64, (base, code), (base + 0x1000, vec![0; 24]), base + 4));
}

#[test]
fn function_after_a_switch_of_64_bits() {
    let base = 0x1_4000_1000u64;
    // The cases are relative to the image.
    let mut code = vec![0xcc; 0x20];
    code.push(0xc3);
    code.resize(0x34, 0xcc);
    code.extend([0x1020u32, 0x1020, 0x1020].iter().flat_map(|a| a.to_le_bytes()));
    assert_eq!(code.len(), 0x40);
    code.extend(LEAF);
    let table: Vec<u8> = [0x20, 0x40, 0x20].iter().flat_map(|n| (base + n).to_le_bytes()).collect();
    assert!(found_at(MODE_64, (base, code), (base + 0x1000, table), base + 0x40));
}

#[test]
fn functions_that_computed_calls_are_let_into() {
    // A single pointer to ENDBR32 or ENDBR64, whatever is before it.
    for (mode, base, last) in [(MODE_32, 0x40_1000u64, 0xfb), (MODE_64, 0x1_4000_1000, 0xfa)] {
        let mut code = vec![0xcc; 0x20];
        code.extend([0xc3, 0x8b, 0xc6, 0xf3, 0x0f, 0x1e, last]);
        code.extend(LEAF);
        let pointer = (base + 0x23).to_le_bytes().to_vec();
        assert!(found_at(mode, (base, code), (base + 0x1000, pointer), base + 0x23));
    }
}

/// Code that installs the handler of a `try` as Delphi does, which has `after`
/// behind its `JMP`.
fn delphi_try(after: &[u8]) -> Vec<u8> {
    let mut code = vec![0xc3; 0x20];
    // XOR EAX, EAX; PUSH EBP; PUSH handler; PUSH FS:[EAX]; MOV FS:[EAX], ESP; RET
    code.extend([0x33, 0xc0, 0x55, 0x68]);
    code.extend((CODE + 0x40).to_le_bytes());
    code.extend([0x64, 0xff, 0x30, 0x64, 0x89, 0x20, 0xc3]);
    code.resize(0x40, 0xcc);
    // Into the library, at the start.
    code.push(0xe9);
    code.extend((-0x45i32).to_le_bytes());
    code.extend(after);
    code.resize(0x70, 0xcc);
    code.extend(LEAF);
    code
}

#[test]
fn what_follows_the_handlers_of_delphi() {
    let base = CODE as u64;
    let data = || (DATA as u64, vec![0; 16]);
    // `finally`: back to the end of the block.
    assert!(found_at(MODE_32, (base, delphi_try(&[0xeb, 0xe0])), data(), base + 0x45));
    // `except on`: two classes, one of which is any.
    let classes: Vec<u8> = [2, DATA, CODE + 0x70, 0, CODE + 0x70].iter().flat_map(|w| w.to_le_bytes()).collect();
    assert!(found_at(MODE_32, (base, delphi_try(&classes)), data(), base + 0x70));
    assert!(!found_at(MODE_32, (base, delphi_try(&classes)), data(), base + 0x45));
}

#[test]
fn virtual_methods_of_delphi() {
    // Of Delphi 3, of 4 to 2007, and of 2009 and later.
    for (size, name) in [(64u32, 28usize), (76, 32), (88, 32)] {
        let mut code = vec![0xc3; 0x24];
        let table = CODE + 0x24;
        let mut words = vec![0u32; size as usize / 4];
        words[0] = table + size;
        // The name comes after the only method that is new in the class, and
        // that after one that every class has.
        words[name / 4] = table + size + 4;
        *words.last_mut().unwrap() = CODE + 0x100;
        words.push(CODE + 0x104);
        code.extend(words.iter().flat_map(|w| w.to_le_bytes()));
        code.extend(b"\x05TForm");
        code.resize(0x100, 0x90);
        code.extend(LEAF);
        code.extend(LEAF);
        for method in [0x100, 0x104] {
            assert!(found_at(MODE_32, (CODE as u64, code.clone()), (DATA as u64, vec![0; 16]), CODE as u64 + method));
        }
        // Without a name it is something else.
        code[(0x24 + size + 4) as usize] = 0;
        assert!(!found_at(MODE_32, (CODE as u64, code), (DATA as u64, vec![0; 16]), CODE as u64 + 0x104));
    }
}

#[test]
fn functions_that_only_jump_on() {
    // A lone pointer, not on a boundary of 16 bytes, to code after NOPs.
    for (mode, base) in [(MODE_32, 0x40_1000u64), (MODE_64, 0x1_4000_1000)] {
        let at = base + 0x28;
        let slot = if mode == MODE_64 { 0x1000 - 0x28 - 6 } else { base as u32 + 0x1000 };
        let import = [&[0xff, 0x25][..], &slot.to_le_bytes()].concat();
        let jump = [&[0xe9][..], &(-0x2di32).to_le_bytes()].concat();
        let other = [&[0x8b, 0x05][..], &slot.to_le_bytes()].concat();
        for (jumps, expected) in [(import, true), (jump, true), (other, false)] {
            let mut code = LEAF.to_vec();
            code.resize(0x20, 0xcc);
            code.push(0xc3);
            code.resize(0x28, 0x90);
            code.extend(jumps);
            code.push(0xc3);
            let data = [at.to_le_bytes(), [0; 8]].concat();
            assert_eq!(found_at(mode, (base, code), (base + 0x1000, data), at), expected);
        }
    }
}

#[test]
fn function_that_must_not_get_to_its_end() {
    // Clang ends the destructor of an abstract class with UD2. UD1 has a
    // reason. Another instruction without meaning speaks against a function.
    let endings: [(&[u8], bool); 3] =
        [(&[0x0f, 0x0b], true), (&[0x67, 0x0f, 0xb9, 0x40, 1], true), (&[0x0f, 0xff], false)];
    for (ending, expected) in endings {
        let mut code = vec![0xcc; 0x20];
        code.push(0xc3);
        code.resize(0x30, 0xcc);
        code.extend([0x8b, 0xc1]);
        code.extend(ending);
        let base = CODE as u64;
        let data = [CODE + 0x30, CODE + 0x20, CODE + 0x20].iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(found_at(MODE_32, (base, code), (DATA as u64, data), base + 0x30), expected, "{ending:x?}");
    }
}
