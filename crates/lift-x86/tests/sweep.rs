//! Every opcode, with and without prefixes (VEX included) and with every ModRM
//! byte, decodes and lifts without panicking.

use lift_core::{Architecture, CodeAddr, CodeSource};
use lift_x86::{Level, X86};

struct Bytes(Vec<u8>);

impl CodeSource for Bytes {
    fn fetch8(&self, addr: u64) -> Option<u8> {
        self.0.get(addr as usize).copied()
    }
    fn fetch16(&self, addr: u64) -> Option<u16> {
        Some(u16::from_le_bytes([self.fetch8(addr)?, self.fetch8(addr + 1)?]))
    }
    fn fetch32(&self, addr: u64) -> Option<u32> {
        Some(self.fetch16(addr)? as u32 | (self.fetch16(addr + 2)? as u32) << 16)
    }
}

#[test]
fn every_encoding_lifts() {
    let mut prefixes: Vec<Vec<u8>> = [&[] as &[u8], &[0x66], &[0x67], &[0xf2], &[0xf3], &[0x48], &[0x26], &[0xf0]]
        .map(<[u8]>::to_vec)
        .to_vec();
    for legacy in [0x66, 0xf2, 0xf3] {
        for map in [0x38, 0x3a] {
            prefixes.push(vec![legacy, 0x0f, map]);
        }
    }
    prefixes.push(vec![0x66, 0x48, 0x0f, 0x3a]);
    // Three-byte VEX prefixes: every map, W, L and pp, with and without a second
    // source register.
    let mut vex = Vec::new();
    for map in 1..=3u8 {
        for low in 0..16u8 {
            let (w, l, pp) = (low >> 3, low >> 2 & 1, low & 3);
            for vvvv in [0b1111, 0b1101] {
                vex.push(vec![0xc4, 0xe0 | map, w << 7 | vvvv << 3 | l << 2 | pp]);
            }
        }
    }
    let levels = [Level::I8086, Level::I186, Level::I286, Level::I386, Level::PentiumD, Level::Skylake];
    let mut panics = Vec::new();
    std::panic::set_hook(Box::new(|_| {}));
    for level in levels {
        for mode in 0..4 {
            let cpu = X86::new(level, mode);
            let legacy = prefixes.iter().map(|p| (p, &[false, true][..]));
            let extra: &[Vec<u8>] = if level == Level::Skylake { &vex } else { &[] };
            for (prefix, escapes) in legacy.chain(extra.iter().map(|p| (p, &[false][..]))) {
                for &two in escapes {
                    for opcode in 0..=255u8 {
                        for modrm in 0..=255u8 {
                            let mut bytes = prefix.clone();
                            if two {
                                bytes.push(0x0f);
                            }
                            bytes.extend([opcode, modrm]);
                            bytes.extend([0x11; 14]);
                            let code = Bytes(bytes);
                            let at = CodeAddr::new(0, mode);
                            let ok = std::panic::catch_unwind(|| {
                                cpu.disassemble(&code, at);
                                cpu.lift(&code, at);
                            });
                            if ok.is_err() {
                                let text = format!("{level:?} mode {mode}: {:02x?}", &code.0[..code.0.len() - 14]);
                                panics.push((opcode, two, text));
                            }
                        }
                    }
                }
            }
        }
    }
    let _ = std::panic::take_hook();
    let total = panics.len();
    // One example of each opcode is enough to find the cause.
    panics.dedup_by_key(|p| (p.0, p.1));
    let examples: Vec<&str> = panics.iter().take(40).map(|p| p.2.as_str()).collect();
    assert!(total == 0, "{total} encodings panic:\n{}", examples.join("\n"));
}
