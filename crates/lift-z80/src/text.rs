//! Instruction text, in Zilog's syntax, with operands left open: `{n}` is a
//! byte, `{nn}` a word, `{r}` a branch target and `{d}` an index displacement.

const RP: [&str; 4] = ["bc", "de", "hl", "sp"];
const CC: [&str; 8] = ["nz", "z", "nc", "c", "po", "pe", "p", "m"];
const ALU: [&str; 8] = ["add a,", "adc a,", "sub", "sbc a,", "and", "xor", "or", "cp"];
const SHIFT: [&str; 8] = ["rlc", "rrc", "rl", "rr", "sla", "sra", "sll", "srl"];
const BLOCK: [[&str; 4]; 4] = [
    ["ldi", "cpi", "ini", "outi"],
    ["ldd", "cpd", "ind", "outd"],
    ["ldir", "cpir", "inir", "otir"],
    ["lddr", "cpdr", "indr", "otdr"],
];
const R: [&str; 8] = ["b", "c", "d", "e", "h", "l", "(hl)", "a"];

/// Whether a `DD` or `FD` prefix changes what an instruction does.
pub(crate) fn indexable(op: u8) -> bool {
    let (x, y, z) = (op >> 6, op >> 3 & 7, op & 7);
    let hl = |r: u8| (4..=6).contains(&r);
    match x {
        0 => match z {
            1 => y == 4 || y & 1 != 0,
            2 => y == 4 || y == 5,
            3 => y == 4 || y == 5,
            4..=6 => hl(y),
            _ => false,
        },
        1 => op != 0x76 && (hl(y) || hl(z)),
        2 => hl(z),
        _ => matches!(op, 0xe1 | 0xe3 | 0xe5 | 0xe9 | 0xf9),
    }
}

/// Whether the instruction reads or writes `(HL)`, which a prefix turns into
/// `(IX+d)`.
pub(crate) fn indirect(op: u8) -> bool {
    let (x, y, z) = (op >> 6, op >> 3 & 7, op & 7);
    match x {
        0 => (4..=6).contains(&z) && y == 6,
        1 => op != 0x76 && (y == 6 || z == 6),
        2 => z == 6,
        _ => false,
    }
}

/// The instruction without a prefix, or with `DD`/`FD` naming `index`. `None`
/// for prefixes, and for instructions that an index does not change.
pub(crate) fn template(op: u8, index: Option<&str>) -> Option<String> {
    if index.is_some() && !indexable(op) {
        return None;
    }
    let (x, y, z) = (op >> 6, (op >> 3 & 7) as usize, (op & 7) as usize);
    let (p, q) = (y >> 1, y & 1);
    let t = |s: &str| Some(s.to_string());
    let r = |n: usize| match index {
        Some(i) if n == 6 => format!("({i}+{{d}})"),
        Some(i) if (n == 4 || n == 5) && !indirect(op) => format!("{i}{}", R[n]),
        _ => R[n].to_string(),
    };
    let hl = index.unwrap_or("hl");
    let rp = |p: usize| if p == 2 { hl } else { RP[p] };
    let rp2 = |p: usize| if p == 3 { "af" } else { rp(p) };
    match (x, z) {
        (0, 0) => match y {
            0 => t("nop"),
            1 => t("ex af,af'"),
            2 => t("djnz {r}"),
            3 => t("jr {r}"),
            _ => Some(format!("jr {},{{r}}", CC[y - 4])),
        },
        (0, 1) if q == 0 => Some(format!("ld {},{{nn}}", rp(p))),
        (0, 1) => Some(format!("add {hl},{}", rp(p))),
        (0, 2) => Some(match y {
            0 => "ld (bc),a".into(),
            1 => "ld a,(bc)".into(),
            2 => "ld (de),a".into(),
            3 => "ld a,(de)".into(),
            4 => format!("ld ({{nn}}),{hl}"),
            5 => format!("ld {hl},({{nn}})"),
            6 => "ld ({nn}),a".into(),
            _ => "ld a,({nn})".into(),
        }),
        (0, 3) => Some(format!("{} {}", if q == 0 { "inc" } else { "dec" }, rp(p))),
        (0, 4) => Some(format!("inc {}", r(y))),
        (0, 5) => Some(format!("dec {}", r(y))),
        (0, 6) => Some(format!("ld {},{{n}}", r(y))),
        (0, _) => t(["rlca", "rrca", "rla", "rra", "daa", "cpl", "scf", "ccf"][y]),
        (1, _) if op == 0x76 => t("halt"),
        (1, _) => Some(format!("ld {},{}", r(y), r(z))),
        (2, _) if y == 2 || y >= 4 => Some(format!("{} {}", ALU[y], r(z))),
        (2, _) => Some(format!("{}{}", ALU[y], r(z))),
        (_, 0) => Some(format!("ret {}", CC[y])),
        (_, 1) if q == 0 => Some(format!("pop {}", rp2(p))),
        (_, 1) => Some(match p {
            0 => "ret".into(),
            1 => "exx".into(),
            2 => format!("jp ({hl})"),
            _ => format!("ld sp,{hl}"),
        }),
        (_, 2) => Some(format!("jp {},{{nn}}", CC[y])),
        (_, 3) => match y {
            0 => t("jp {nn}"),
            1 => None,
            2 => t("out ({n}),a"),
            3 => t("in a,({n})"),
            4 => Some(format!("ex (sp),{hl}")),
            5 => t("ex de,hl"),
            6 => t("di"),
            _ => t("ei"),
        },
        (_, 4) => Some(format!("call {},{{nn}}", CC[y])),
        (_, 5) if q == 0 => Some(format!("push {}", rp2(p))),
        (_, 5) => (p == 0).then(|| "call {nn}".into()),
        (_, 6) if y == 2 || y >= 4 => Some(format!("{} {{n}}", ALU[y])),
        (_, 6) => Some(format!("{}{{n}}", ALU[y])),
        _ => Some(format!("rst ${:02x}", y * 8)),
    }
}

/// The instruction after a `CB` prefix, or after `DD CB d` / `FD CB d`.
pub(crate) fn bits(op: u8, index: Option<&str>) -> String {
    let (x, y, z) = (op >> 6, (op >> 3 & 7) as usize, (op & 7) as usize);
    let operand = match index {
        Some(i) => format!("({i}+{{d}})"),
        None => R[z].to_string(),
    };
    // The indexed forms also copy their result to a register.
    let copy = if index.is_some() && z != 6 && x != 1 { format!(",{}", R[z]) } else { String::new() };
    match x {
        0 => format!("{} {operand}{copy}", SHIFT[y]),
        1 => format!("bit {y},{operand}"),
        2 => format!("res {y},{operand}{copy}"),
        _ => format!("set {y},{operand}{copy}"),
    }
}

/// The instruction after an `ED` prefix. `None` where it does nothing.
pub(crate) fn extended(op: u8) -> Option<String> {
    let (x, y, z) = (op >> 6, (op >> 3 & 7) as usize, (op & 7) as usize);
    let (p, q) = (y >> 1, y & 1);
    let t = |s: &str| Some(s.to_string());
    match (x, z) {
        (1, 0) if y == 6 => t("in (c)"),
        (1, 0) => Some(format!("in {},(c)", R[y])),
        (1, 1) if y == 6 => t("out (c),0"),
        (1, 1) => Some(format!("out (c),{}", R[y])),
        (1, 2) => Some(format!("{} hl,{}", if q == 0 { "sbc" } else { "adc" }, RP[p])),
        (1, 3) if q == 0 => Some(format!("ld ({{nn}}),{}", RP[p])),
        (1, 3) => Some(format!("ld {},({{nn}})", RP[p])),
        (1, 4) => t("neg"),
        (1, 5) => t(if y == 1 { "reti" } else { "retn" }),
        (1, 6) => t(["im 0", "im 0", "im 1", "im 2"][y & 3]),
        (1, 7) => {
            [Some("ld i,a"), Some("ld r,a"), Some("ld a,i"), Some("ld a,r"), Some("rrd"), Some("rld"), None, None][y]
                .map(String::from)
        }
        (2, 0..=3) if y >= 4 => t(BLOCK[y - 4][z]),
        _ => None,
    }
}

/// Bytes the operands of a template take.
pub(crate) fn operand_bytes(t: &str) -> u64 {
    let count = |hole, size| t.matches(hole).count() as u64 * size;
    count("{n}", 1) + count("{nn}", 2) + count("{r}", 1) + count("{d}", 1)
}
