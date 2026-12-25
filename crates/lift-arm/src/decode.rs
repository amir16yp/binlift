//! The base layers: ARMv4 and first-generation Thumb.

use crate::insn::*;
use crate::{Encoding, Extension};

/// The ARMv4 instruction set, including the BX that comes with Thumb support.
pub struct ArmV4;

impl Extension for ArmV4 {
    fn name(&self) -> &'static str {
        "ARMv4"
    }
    fn decode(&self, bits: Encoding, addr: u32) -> Option<Insn> {
        let Encoding::Arm(w) = bits else { return None };
        Some(decode_arm(w, addr)).filter(defined)
    }
}

/// Thumb as introduced with ARMv4T: re-encodings of ARMv4 operations.
pub struct ThumbV1;

impl Extension for ThumbV1 {
    fn name(&self) -> &'static str {
        "Thumb"
    }
    fn decode(&self, bits: Encoding, addr: u32) -> Option<Insn> {
        let Encoding::Thumb(h, next) = bits else { return None };
        Some(decode_thumb(h, next, addr)).filter(defined)
    }
}

fn defined(i: &Insn) -> bool {
    !matches!(i.op, Op::Undefined { .. })
}

fn bit(w: u32, n: u32) -> bool {
    w >> n & 1 != 0
}
fn reg(w: u32, n: u32) -> u8 {
    (w >> n & 15) as u8
}
fn sext(v: u32, bits: u32) -> u32 {
    ((v << (32 - bits)) as i32 >> (32 - bits)) as u32
}

fn shifted_reg(w: u32) -> Operand2 {
    let (rm, shift) = (reg(w, 0), Shift::from_bits(w >> 5));
    if bit(w, 4) {
        Operand2::ShiftReg { rm, shift, rs: reg(w, 8) }
    } else {
        Operand2::ShiftImm { rm, shift, amount: (w >> 7 & 31) as u8 }
    }
}

fn rotated_imm(w: u32) -> Operand2 {
    let rot = (w >> 8 & 15) * 2;
    let value = (w & 0xff).rotate_right(rot);
    Operand2::Imm { value, carry: (rot != 0).then_some(value >> 31 != 0) }
}

fn decode_arm(w: u32, addr: u32) -> Insn {
    Insn { addr, size: 4, thumb: false, cond: Cond::from_bits(w >> 28), op: arm_op(w, addr) }
}

fn arm_op(w: u32, addr: u32) -> Op {
    let undefined = Op::Undefined { raw: w };
    match w >> 25 & 7 {
        0b000 if w & 0x0fff_fff0 == 0x012f_ff10 => Op::Bx { rm: reg(w, 0) },
        // Bits 7 and 4 both set: multiplies, swaps and halfword transfers.
        0b000 if w & 0x90 == 0x90 => arm_extension(w),
        // Opcodes TST..CMN without S are the PSR transfers.
        0b000 | 0b001 if w >> 23 & 3 == 0b10 && !bit(w, 20) => arm_psr(w),
        0b000 | 0b001 => Op::Dp {
            op: DpOp::from_bits(w >> 21),
            s: bit(w, 20),
            rd: reg(w, 12),
            rn: reg(w, 16),
            op2: if bit(w, 25) { rotated_imm(w) } else { shifted_reg(w) },
        },
        0b011 if bit(w, 4) => undefined,
        0b010 | 0b011 => {
            let pre = bit(w, 24);
            Op::Mem {
                load: bit(w, 20),
                width: if bit(w, 22) { Width::Byte } else { Width::Word },
                rd: reg(w, 12),
                rn: reg(w, 16),
                off: if bit(w, 25) { shifted_reg(w) } else { Operand2::imm(w & 0xfff) },
                pre,
                up: bit(w, 23),
                wb: !pre || bit(w, 21),
                user: !pre && bit(w, 21),
            }
        }
        0b100 => Op::Multi {
            load: bit(w, 20),
            rn: reg(w, 16),
            list: w as u16,
            pre: bit(w, 24),
            up: bit(w, 23),
            wb: bit(w, 21),
            s: bit(w, 22),
        },
        0b101 => {
            Op::Branch { target: addr.wrapping_add(8).wrapping_add(sext(w & 0xff_ffff, 24) << 2), link: bit(w, 24) }
        }
        0b111 if bit(w, 24) => Op::Swi { imm: w & 0xff_ffff },
        _ => undefined,
    }
}

fn arm_extension(w: u32) -> Op {
    let s = bit(w, 20);
    match (w >> 5 & 3, w >> 23 & 3) {
        (0, 0b00) if !bit(w, 22) => {
            Op::Mul { s, rd: reg(w, 16), rm: reg(w, 0), rs: reg(w, 8), acc: bit(w, 21).then_some(reg(w, 12)) }
        }
        (0, 0b01) => Op::MulLong {
            signed: bit(w, 22),
            acc: bit(w, 21),
            s,
            lo: reg(w, 12),
            hi: reg(w, 16),
            rm: reg(w, 0),
            rs: reg(w, 8),
        },
        (0, 0b10) if w & 0x0030_0f00 == 0 => {
            Op::Swp { byte: bit(w, 22), rd: reg(w, 12), rm: reg(w, 0), rn: reg(w, 16) }
        }
        (0, _) => Op::Undefined { raw: w },
        (sh, _) => {
            let load = s;
            let width = match sh {
                1 => Width::Half,
                2 if load => Width::SByte,
                3 if load => Width::SHalf,
                // LDRD/STRD arrived with ARMv5TE.
                _ => return Op::Undefined { raw: w },
            };
            let pre = bit(w, 24);
            let off = if bit(w, 22) { Operand2::imm(w >> 4 & 0xf0 | w & 15) } else { Operand2::reg(reg(w, 0)) };
            let (rd, rn) = (reg(w, 12), reg(w, 16));
            Op::Mem { load, width, rd, rn, off, pre, up: bit(w, 23), wb: !pre || bit(w, 21), user: false }
        }
    }
}

fn arm_psr(w: u32) -> Op {
    let spsr = bit(w, 22);
    if bit(w, 21) {
        let mask = (w >> 16 & 15) as u8;
        if bit(w, 25) {
            return Op::Msr { spsr, mask, src: rotated_imm(w) };
        }
        if w & 0xff0 == 0 {
            return Op::Msr { spsr, mask, src: Operand2::reg(reg(w, 0)) };
        }
    } else if !bit(w, 25) && w & 0xfff == 0 {
        return Op::Mrs { spsr, rd: reg(w, 12) };
    }
    Op::Undefined { raw: w }
}

/// Decode a Thumb instruction. `next` is the following halfword, used to join
/// the two halves of a BL into one instruction.
fn decode_thumb(h: u16, next: Option<u16>, addr: u32) -> Insn {
    let w = h as u32;
    let mut size = 2;
    let mut cond = Cond::Al;
    let lo = |n: u32| (w >> n & 7) as u8;
    let undefined = Op::Undefined { raw: w };
    let dp = |op, rd, rn, op2| Op::Dp { op, s: true, rd, rn, op2 };
    let mem =
        |load, width, rd, rn, off| Op::Mem { load, width, rd, rn, off, pre: true, up: true, wb: false, user: false };
    let imm5 = w >> 6 & 31;
    let imm8 = w & 0xff;

    let op = match w >> 12 {
        0 | 1 if w >> 11 & 3 != 3 => dp(
            DpOp::Mov,
            lo(0),
            0,
            Operand2::ShiftImm { rm: lo(3), shift: Shift::from_bits(w >> 11), amount: imm5 as u8 },
        ),
        1 => {
            let op2 = if bit(w, 10) { Operand2::imm(lo(6) as u32) } else { Operand2::reg(lo(6)) };
            dp(if bit(w, 9) { DpOp::Sub } else { DpOp::Add }, lo(0), lo(3), op2)
        }
        2 | 3 => {
            let op = [DpOp::Mov, DpOp::Cmp, DpOp::Add, DpOp::Sub][(w >> 11 & 3) as usize];
            dp(op, lo(8), lo(8), Operand2::imm(imm8))
        }
        4 if w >> 10 == 0b010000 => thumb_alu(w),
        4 if w >> 10 == 0b010001 => {
            let rd = lo(0) | (w >> 4 & 8) as u8;
            let rm = reg(w, 3);
            match w >> 8 & 3 {
                0 => Op::Dp { op: DpOp::Add, s: false, rd, rn: rd, op2: Operand2::reg(rm) },
                1 => dp(DpOp::Cmp, 0, rd, Operand2::reg(rm)),
                2 => Op::Dp { op: DpOp::Mov, s: false, rd, rn: 0, op2: Operand2::reg(rm) },
                _ if bit(w, 7) => undefined,
                _ => Op::Bx { rm },
            }
        }
        4 => mem(true, Width::Word, lo(8), PC, Operand2::imm(imm8 * 4)),
        5 => {
            let (load, width) = [
                (false, Width::Word),
                (false, Width::Half),
                (false, Width::Byte),
                (true, Width::SByte),
                (true, Width::Word),
                (true, Width::Half),
                (true, Width::Byte),
                (true, Width::SHalf),
            ][(w >> 9 & 7) as usize];
            mem(load, width, lo(0), lo(3), Operand2::reg(lo(6)))
        }
        6 => mem(bit(w, 11), Width::Word, lo(0), lo(3), Operand2::imm(imm5 * 4)),
        7 => mem(bit(w, 11), Width::Byte, lo(0), lo(3), Operand2::imm(imm5)),
        8 => mem(bit(w, 11), Width::Half, lo(0), lo(3), Operand2::imm(imm5 * 2)),
        9 => mem(bit(w, 11), Width::Word, lo(8), SP, Operand2::imm(imm8 * 4)),
        10 => {
            let rn = if bit(w, 11) { SP } else { PC };
            Op::Dp { op: DpOp::Add, s: false, rd: lo(8), rn, op2: Operand2::imm(imm8 * 4) }
        }
        11 if w >> 8 & 15 == 0 => {
            let op = if bit(w, 7) { DpOp::Sub } else { DpOp::Add };
            Op::Dp { op, s: false, rd: SP, rn: SP, op2: Operand2::imm((w & 0x7f) * 4) }
        }
        11 if w >> 9 & 3 == 2 => {
            let load = bit(w, 11);
            let extra = if !bit(w, 8) { 0 } else { 1 << if load { PC } else { LR } };
            Op::Multi { load, rn: SP, list: (imm8 | extra) as u16, pre: !load, up: load, wb: true, s: false }
        }
        12 => Op::Multi { load: bit(w, 11), rn: lo(8), list: imm8 as u16, pre: false, up: true, wb: true, s: false },
        13 => match w >> 8 & 15 {
            14 => undefined,
            15 => Op::Swi { imm: imm8 },
            c => {
                cond = Cond::from_bits(c);
                Op::Branch { target: addr.wrapping_add(4).wrapping_add(sext(imm8, 8) << 1), link: false }
            }
        },
        14 if !bit(w, 11) => {
            Op::Branch { target: addr.wrapping_add(4).wrapping_add(sext(w & 0x7ff, 11) << 1), link: false }
        }
        15 if !bit(w, 11) => {
            let high = sext(w & 0x7ff, 11) << 12;
            match next.map(u32::from) {
                Some(n) if n >> 11 == 0b11111 => {
                    size = 4;
                    let target = addr.wrapping_add(4).wrapping_add(high).wrapping_add((n & 0x7ff) << 1);
                    Op::Branch { target, link: true }
                }
                _ => Op::BlHigh { off: high },
            }
        }
        15 => Op::BlLow { off: (w & 0x7ff) << 1 },
        _ => undefined,
    };
    Insn { addr, size, thumb: true, cond, op }
}

fn thumb_alu(w: u32) -> Op {
    let (rd, rm) = ((w & 7) as u8, (w >> 3 & 7) as u8);
    let dp = |op, rn, op2| Op::Dp { op, s: true, rd, rn, op2 };
    let shift = |shift| dp(DpOp::Mov, 0, Operand2::ShiftReg { rm: rd, shift, rs: rm });
    let plain = |op| dp(op, rd, Operand2::reg(rm));
    match w >> 6 & 15 {
        0 => plain(DpOp::And),
        1 => plain(DpOp::Eor),
        2 => shift(Shift::Lsl),
        3 => shift(Shift::Lsr),
        4 => shift(Shift::Asr),
        5 => plain(DpOp::Adc),
        6 => plain(DpOp::Sbc),
        7 => shift(Shift::Ror),
        8 => plain(DpOp::Tst),
        9 => dp(DpOp::Rsb, rm, Operand2::imm(0)),
        10 => plain(DpOp::Cmp),
        11 => plain(DpOp::Cmn),
        12 => plain(DpOp::Orr),
        13 => Op::Mul { s: true, rd, rm: rd, rs: rm, acc: None },
        14 => plain(DpOp::Bic),
        _ => plain(DpOp::Mvn),
    }
}
