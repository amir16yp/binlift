//! Windows programs that unpack themselves when they start.

use binlift::unpack::{may_be_packed, unpack};
use lift_analysis::Options;
use lift_formats::pe::Pe;

const BASE: u32 = 0x40_0000;
/// Where the only section is, and how much of it is in the file.
const SECTION: u32 = 0x1000;
const RAW: u32 = 0x400;
/// Most of the section is empty, for the unpacked code.
const VIRTUAL: u32 = 0x10_0000;

/// A 32-bit program of one section, which starts with `code`.
fn program(code: &[u8]) -> Vec<u8> {
    let mut b = vec![0; (RAW + RAW) as usize];
    let mut put = |at: usize, bytes: &[u8]| b[at..at + bytes.len()].copy_from_slice(bytes);
    let (header, optional, sections) = (0x40, 0x58, 0x58 + 224);
    put(0, b"MZ");
    put(0x3c, &(header as u32).to_le_bytes());
    put(header, b"PE\0\0\x4c\x01\x01\0");
    put(header + 20, &[224, 0, 2, 1]);
    put(optional, &[0x0b, 1]);
    let fields = [(16, SECTION), (28, BASE), (32, 0x1000), (36, 0x200), (56, SECTION + VIRTUAL), (60, RAW), (92, 16)];
    for (at, value) in fields {
        put(optional + at, &u32::to_le_bytes(value));
    }
    put(sections, b".text");
    for (i, value) in [VIRTUAL, SECTION, RAW, RAW].into_iter().enumerate() {
        put(sections + 8 + 4 * i, &value.to_le_bytes());
    }
    put(sections + 36, &0xe000_0020u32.to_le_bytes());
    put(RAW as usize, code);
    b
}

fn lift(code: &[u8]) -> anyhow::Result<binlift::Lifted> {
    binlift::lift(&program(code), &Options::default(), &[])
}

fn refused(code: &[u8]) {
    let error = lift(code).err().expect("it is packed").to_string();
    assert!(error.contains("packed") && error.contains("0x441000"), "{error}");
}

#[test]
fn jump_to_unpacked_code() {
    refused(&[0xe9, 0xfb, 0xff, 0x03, 0x00]); // jmp 0x441000
}

#[test]
fn return_to_unpacked_code() {
    refused(&[0x68, 0x00, 0x10, 0x44, 0x00, 0xc3]); // push 0x441000; ret
}

/// Nothing says that a call does not return, and then come zeroes.
#[test]
fn code_that_ends_with_a_call() {
    let l = lift(&[0xe8, 0x0b, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xeb, 0xfe]).unwrap(); // call 0x401010; jmp $
    let code: u64 = l.program.code_ranges().iter().map(|r| r.end - r.start).sum();
    assert!(code < 64, "{code} bytes of zeroes taken for code");
}

/// Where the test's unpackers read the names and slots of imports.
const SLOTS: usize = 0x200;

/// Shaped as UPX's: registers saved, code unpacked, functions looked up, and the
/// memory protected again. The code calls the function whose slot is at 0x442000.
///
///     pushad
///     mov esi, 0x401100
///     mov edi, 0x441000
///     mov ecx, 16
///     1: lodsb
///     xor al, 0x5a
///     stosb
///     loop 1b
///     push 0x401110
///     call [0x401200]
///     push 0x401120
///     push eax
///     call [0x401204]
///     mov [0x442000], eax
///     push esp
///     push 4
///     push 0x1000
///     push 0x441000
///     call [0x401208]
///     popad
///     push 0x441000
///     ret
#[rustfmt::skip]
const UNPACKER_32: &[u8] = &[
    0x60, 0xbe, 0x00, 0x11, 0x40, 0x00, 0xbf, 0x00, 0x10, 0x44, 0x00, 0xb9, 0x10, 0x00, 0x00, 0x00,
    0xac, 0x34, 0x5a, 0xaa, 0xe2, 0xfa, 0x68, 0x10, 0x11, 0x40, 0x00, 0xff, 0x15, 0x00, 0x12, 0x40,
    0x00, 0x68, 0x20, 0x11, 0x40, 0x00, 0x50, 0xff, 0x15, 0x04, 0x12, 0x40, 0x00, 0xa3, 0x00, 0x20,
    0x44, 0x00, 0x54, 0x6a, 0x04, 0x68, 0x00, 0x10, 0x00, 0x00, 0x68, 0x00, 0x10, 0x44, 0x00, 0xff,
    0x15, 0x08, 0x12, 0x40, 0x00, 0x61, 0x68, 0x00, 0x10, 0x44, 0x00, 0xc3,
];

/// The same for 64-bit programs.
///
///     push rbx
///     sub rsp, 48
///     mov esi, 0x401100
///     mov edi, 0x441000
///     mov ecx, 16
///     1: lodsb
///     xor al, 0x5a
///     stosb
///     loop 1b
///     mov ecx, 0x401110
///     call [0x401200]
///     mov rcx, rax
///     mov edx, 0x401120
///     call [0x401208]
///     mov [0x442000], rax
///     mov ecx, 0x441000
///     mov edx, 0x1000
///     mov r8d, 4
///     lea r9, [rsp + 40]
///     call [0x401210]
///     add rsp, 48
///     pop rbx
///     push 0x441000
///     ret
#[rustfmt::skip]
const UNPACKER_64: &[u8] = &[
    0x53, 0x48, 0x83, 0xec, 0x30, 0xbe, 0x00, 0x11, 0x40, 0x00, 0xbf, 0x00, 0x10, 0x44, 0x00, 0xb9,
    0x10, 0x00, 0x00, 0x00, 0xac, 0x34, 0x5a, 0xaa, 0xe2, 0xfa, 0xb9, 0x10, 0x11, 0x40, 0x00, 0xff,
    0x14, 0x25, 0x00, 0x12, 0x40, 0x00, 0x48, 0x89, 0xc1, 0xba, 0x20, 0x11, 0x40, 0x00, 0xff, 0x14,
    0x25, 0x08, 0x12, 0x40, 0x00, 0x48, 0x89, 0x04, 0x25, 0x00, 0x20, 0x44, 0x00, 0xb9, 0x00, 0x10,
    0x44, 0x00, 0xba, 0x00, 0x10, 0x00, 0x00, 0x41, 0xb8, 0x04, 0x00, 0x00, 0x00, 0x4c, 0x8d, 0x4c,
    0x24, 0x28, 0xff, 0x14, 0x25, 0x10, 0x12, 0x40, 0x00, 0x48, 0x83, 0xc4, 0x30, 0x5b, 0x68, 0x00,
    0x10, 0x44, 0x00, 0xc3,
];

/// `unpacker` with the packed `code` and its imports, in the layout above.
fn packed(unpacker: &[u8], code: &[u8], wide: bool) -> Vec<u8> {
    let step = if wide { 8 } else { 4 };
    let mut s = vec![0; RAW as usize];
    let mut put = |at: usize, bytes: &[u8]| s[at..at + bytes.len()].copy_from_slice(bytes);
    put(0, unpacker);
    let mut hidden = code.to_vec();
    hidden.resize(16, 0);
    put(0x100, &hidden.iter().map(|b| b ^ 0x5a).collect::<Vec<_>>());
    put(0x110, b"KERNEL32.DLL");
    put(0x120, b"GetVersion");
    // One library, with its functions named where the slots are.
    for (at, value) in [(0x300 + 12, SECTION + 0x110), (0x300 + 16, SECTION + SLOTS as u32)] {
        put(at, &value.to_le_bytes());
    }
    for (i, name) in ["LoadLibraryA", "GetProcAddress", "VirtualProtect"].into_iter().enumerate() {
        let hint = 0x340 + 0x20 * i;
        put(hint + 2, name.as_bytes());
        put(SLOTS + step * i, &(SECTION + hint as u32).to_le_bytes());
    }
    let mut b = program(&s);
    let import = 0x58 + if wide { 112 } else { 96 } + 8;
    if wide {
        // Turn the headers into those of PE32+, whose addresses are wider.
        b[0x44..0x46].copy_from_slice(&0x8664u16.to_le_bytes());
        b[0x54] = 240;
        b[0x58..0x5a].copy_from_slice(&0x20bu16.to_le_bytes());
        b[0x58 + 24..0x58 + 32].copy_from_slice(&(BASE as u64).to_le_bytes());
        b[0x58 + 92..0x58 + 96].fill(0);
        b[0x58 + 108] = 16;
        b.copy_within(0x58 + 224..0x58 + 264, 0x58 + 240);
    }
    b[import..import + 4].copy_from_slice(&(SECTION + 0x300).to_le_bytes());
    b[import + 4..import + 8].copy_from_slice(&40u32.to_le_bytes());
    b
}

fn check_unpacked(file: &[u8], wide: bool) {
    assert!(may_be_packed(file));
    let out = unpack(file).unwrap();
    let pe = Pe::parse(&out).unwrap();
    assert_eq!(pe.wide, wide);
    assert_eq!(pe.entry, 0x4_1000);
    let import = pe.imports(&out).into_iter().find(|i| i.slot == 0x44_2000).expect("the import that was looked up");
    assert_eq!((import.dll.as_str(), import.name.as_deref()), ("KERNEL32.DLL", Some("GetVersion")));
    // Those of the unpacker are still there as well.
    assert_eq!(pe.imports(&out).len(), 4);
    let l = binlift::lift(&out, &Options::default(), &[]).unwrap();
    assert!(l.program.functions.keys().any(|a| a.addr == 0x44_1000));
}

#[test]
fn unpacks_32_bit_program() {
    // call [0x442000]; ret
    check_unpacked(&packed(UNPACKER_32, &[0xff, 0x15, 0x00, 0x20, 0x44, 0x00, 0xc3], false), false);
}

#[test]
fn unpacks_64_bit_program() {
    // call [rip + 0xffa]; ret
    check_unpacked(&packed(UNPACKER_64, &[0xff, 0x15, 0xfa, 0x0f, 0x00, 0x00, 0xc3], true), true);
}

#[test]
fn unpacks_what_was_unpacked() {
    // mov byte [0x443000], 0xf4; jmp 0x443000
    let second = [0xc6, 0x05, 0x00, 0x30, 0x44, 0x00, 0xf4, 0xe9, 0xf4, 0x1f, 0x00, 0x00];
    let out = unpack(&packed(UNPACKER_32, &second, false)).unwrap();
    let pe = Pe::parse(&out).unwrap();
    assert_eq!(pe.entry, 0x4_3000);
    assert_eq!(out[pe.offset(pe.entry).unwrap()], 0xf4);
}

/// A program that is only unusual in that its code is writable.
#[test]
fn leaves_other_programs() {
    let file = program(&[0xc3]);
    assert!(unpack(&file).is_err());
    assert_eq!(binlift::unpack::if_packed(file.clone()), file);
}
