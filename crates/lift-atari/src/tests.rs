use crate::*;
use lift_core::*;

/// A ROM with a word (such as a vector) at some places.
fn rom_with(len: usize, words: &[(usize, u16)]) -> Vec<u8> {
    let mut b = vec![0xea; len];
    for &(at, w) in words {
        b[at..at + 2].copy_from_slice(&w.to_le_bytes());
    }
    b
}

#[test]
fn a2600_bank_schemes() {
    use a2600::{Cart, Scheme};
    let id = |b: &[u8]| Cart::identify(b).unwrap();
    // Uniform filler looks like Superchip RAM; break it up.
    let varied = |n: usize| (0..n).map(|i| (i * 7 / 3) as u8).collect::<Vec<_>>();
    assert_eq!(id(&varied(0x1000)).scheme, Scheme::Flat);
    assert_eq!(id(&varied(0x2000)), Cart { scheme: Scheme::F8, superchip: false });
    assert_eq!(id(&vec![0xea; 0x4000]), Cart { scheme: Scheme::F6, superchip: true });
    let mut e0 = varied(0x2000);
    e0[0x100..0x103].copy_from_slice(&[0xad, 0xe0, 0x1f]);
    assert_eq!(id(&e0).scheme, Scheme::E0);
    let mut tiger = varied(0x2000);
    tiger[0x100..0x105].copy_from_slice(&[0x85, 0x3f, 0xea, 0x85, 0x3f]);
    assert_eq!(id(&tiger).scheme, Scheme::Tiger);
    assert!(Cart::identify(&vec![0; 0x2800]).unwrap_err().contains("DPC"));
}

#[test]
fn a2600_banks_and_mirrors() {
    let i = Atari2600Rom.load(&rom_with(0x2000, &[(0xffc, 0xd000), (0x1ffc, 0x1234)])).unwrap();
    assert_eq!(i.entry.addr, 0x1_f234);
    assert_eq!(i.functions.len(), 2);
    assert_eq!(i.resolve(i.entry, 0x3456), Some(0x1_f456));
    assert_eq!(i.resolve(i.entry, 0x0180), Some(0x80), "RAM");
    assert_eq!(i.resolve(i.entry, 0x0284), Some(0x284), "timer");
    assert_eq!(i.read_const(0x1_fff8, Ty::I8), None, "reading a hot spot has an effect");
    let h = &i.segments.last().unwrap().bytes;
    assert_eq!(a2600::Cart::from_header(h).unwrap().scheme, a2600::Scheme::F8);
    // 2K appears twice, but is stored once.
    let i = Atari2600Rom.load(&rom_with(0x800, &[(0x7fc, 0xf010)])).unwrap();
    assert_eq!((i.entry.addr, i.segments[0].bytes.len()), (0xf810, 0x800));
}

#[test]
fn a5200_firmware_and_layouts() {
    let f = a5200::firmware();
    assert_eq!(f.len(), 0x800);
    // "A" (screen code 33) has pixels in its top row; graphics are blank.
    assert!(f[33 * 8] != 0 && f[70 * 8..71 * 8] == [0; 8]);
    let i = Atari5200Rom.load(&rom_with(0x2000, &[(0x1ffe, 0x4010)])).unwrap();
    let start = i.functions.iter().find(|f| f.name == "start").unwrap();
    assert_eq!(start.at.addr, 0xa010, "8K repeats four times");
    assert!(i.entry.addr >= 0xfc00);

    // Jumps between both halves mean two chips.
    let jumps: Vec<(usize, u16)> =
        (0..20).map(|n| (0x100 + n * 0x200 + 1, if n % 2 == 0 { 0x4100 } else { 0xb100 })).collect();
    let mut b = rom_with(0x4000, &jumps);
    for (at, _) in &jumps {
        b[at - 1] = 0x4c;
    }
    assert!(a5200::Cart::parse(&b).unwrap().0.two_chips);
    let c = a5200::Cart { two_chips: true }.canonical(0x4000);
    assert_eq!((c(0x7123), c(0x9123), c(0xb123), c(0x123)), (0x5123, 0xb123, 0xb123, 0x123));
}

#[test]
fn a7800_headers() {
    let mut b = vec![1];
    b.extend(b"ATARI7800");
    b.resize(128, 0);
    b[17..21].copy_from_slice(b"Game");
    b[54] = 2 | 4;
    b.extend(rom_with(0x2_0000, &[(0x1_fffa, 0xc100), (0x1_fffc, 0xc200), (0x1_fffe, 0xc300)]));
    let i = Atari7800Rom.load(&b).unwrap();
    assert_eq!((i.title.as_str(), i.entry.addr), ("Game", 0x7_c200));
    assert_eq!(i.segments[7].addr, 0x7_c000);
    let h = &i.segments.last().unwrap().bytes;
    assert_eq!(a7800::Cart::from_header(h).unwrap().low, a7800::Low::Ram);
    b[54] = 0x20;
    assert!(Atari7800Rom.load(&b).is_err());
}

#[test]
fn consoles_are_told_apart() {
    let all: [&dyn BinaryFormat; 3] = [&Atari2600Rom, &Atari5200Rom, &Atari7800Rom];
    let best = |b: &[u8]| {
        let found = all.iter().filter_map(|f| f.detect(b)).max_by_key(|d| d.confidence);
        found.map(|d| d.format)
    };
    let program = |code: &[u8], words: &[(usize, u16)]| {
        let mut b = rom_with(0x4000, words);
        b[..code.len()].copy_from_slice(code);
        b
    };
    let v2600 = program(&[0x85, 0, 0x85, 2, 0x85, 2, 0x8d, 0x96, 2], &[(0x3ffc, 0xf000)]);
    assert_eq!(best(&v2600), Some("Atari 2600 ROM"));
    let v5200 = program(&[0x8d, 0x1a, 0xc0, 0x8d, 0, 0xd4], &[(0x3ffe, 0x8000)]);
    assert_eq!(best(&v5200), Some("Atari 5200 ROM"));
    let mut v7800 = program(&[0x85, 0x3c, 0x85, 0x2c, 0x85, 0x30], &[(0x3ffc, 0xc000)]);
    v7800[0x3ff8..0x3ffa].copy_from_slice(&[0xff, 0xc7]);
    assert_eq!(best(&v7800), Some("Atari 7800 ROM"));
    assert_eq!(best(&vec![0; 0x4000]), None);
}
