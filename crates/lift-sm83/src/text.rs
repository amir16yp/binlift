//! Instruction text, in the syntax of RGBDS.

pub(crate) const R: [&str; 8] = ["b", "c", "d", "e", "h", "l", "[hl]", "a"];
const RP: [&str; 4] = ["bc", "de", "hl", "sp"];
const RP2: [&str; 4] = ["bc", "de", "hl", "af"];
const CC: [&str; 4] = ["nz", "z", "nc", "c"];
const ALU: [&str; 8] = ["add a,", "adc a,", "sub", "sbc a,", "and", "xor", "or", "cp"];
const SHIFT: [&str; 8] = ["rlc", "rrc", "rl", "rr", "sla", "sra", "swap", "srl"];

/// The instruction with its operands left open: `{n}` is a byte, `{nn}` a word,
/// `{r}` a branch target, `{s}` a signed offset and `{h}` an address in the
/// last page. `None` for undefined opcodes and the `CB` prefix.
pub(crate) fn template(op: u8) -> Option<String> {
    let (x, y, z) = (op >> 6, (op >> 3 & 7) as usize, (op & 7) as usize);
    let (p, q) = (y >> 1, y & 1);
    let t = |s: &str| Some(s.to_string());
    match (x, z) {
        (0, 0) => match y {
            0 => t("nop"),
            1 => t("ld [{nn}], sp"),
            2 => t("stop"),
            3 => t("jr {r}"),
            _ => Some(format!("jr {}, {{r}}", CC[y - 4])),
        },
        (0, 1) if q == 0 => Some(format!("ld {}, {{nn}}", RP[p])),
        (0, 1) => Some(format!("add hl, {}", RP[p])),
        (0, 2) => {
            let at = ["[bc]", "[de]", "[hl+]", "[hl-]"][p];
            Some(if q == 0 { format!("ld {at}, a") } else { format!("ld a, {at}") })
        }
        (0, 3) => Some(format!("{} {}", if q == 0 { "inc" } else { "dec" }, RP[p])),
        (0, 4) => Some(format!("inc {}", R[y])),
        (0, 5) => Some(format!("dec {}", R[y])),
        (0, 6) => Some(format!("ld {}, {{n}}", R[y])),
        (0, _) => t(["rlca", "rrca", "rla", "rra", "daa", "cpl", "scf", "ccf"][y]),
        (1, _) if op == 0x76 => t("halt"),
        (1, _) => Some(format!("ld {}, {}", R[y], R[z])),
        (2, _) => Some(format!("{} {}", ALU[y], R[z])),
        (_, 0) => match y {
            4 => t("ldh [{h}], a"),
            5 => t("add sp, {s}"),
            6 => t("ldh a, [{h}]"),
            7 => t("ld hl, sp+{s}"),
            _ => Some(format!("ret {}", CC[y])),
        },
        (_, 1) if q == 0 => Some(format!("pop {}", RP2[p])),
        (_, 1) => t(["ret", "reti", "jp hl", "ld sp, hl"][p]),
        (_, 2) => match y {
            4 => t("ldh [c], a"),
            5 => t("ld [{nn}], a"),
            6 => t("ldh a, [c]"),
            7 => t("ld a, [{nn}]"),
            _ => Some(format!("jp {}, {{nn}}", CC[y])),
        },
        (_, 3) => match y {
            0 => t("jp {nn}"),
            6 => t("di"),
            7 => t("ei"),
            _ => None,
        },
        (_, 4) => (y < 4).then(|| format!("call {}, {{nn}}", CC[y])),
        (_, 5) if q == 0 => Some(format!("push {}", RP2[p])),
        (_, 5) => (p == 0).then(|| "call {nn}".into()),
        (_, 6) => Some(format!("{} {{n}}", ALU[y])),
        _ => Some(format!("rst ${:02x}", y * 8)),
    }
}

/// The instruction after a `CB` prefix.
pub(crate) fn prefixed(op: u8) -> String {
    let (y, r) = (op >> 3 & 7, R[(op & 7) as usize]);
    match op >> 6 {
        0 => format!("{} {r}", SHIFT[y as usize]),
        1 => format!("bit {y}, {r}"),
        2 => format!("res {y}, {r}"),
        _ => format!("set {y}, {r}"),
    }
}

/// Bytes of an instruction, prefix and operands included.
pub fn length(op: u8) -> u32 {
    match op {
        0xcb | 0x10 => 2,
        _ => match template(op) {
            Some(t) if t.contains("{nn}") => 3,
            Some(t) if t.contains('{') => 2,
            _ => 1,
        },
    }
}
