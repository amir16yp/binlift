//! High-level replacement for the boot ROM: interrupt entry and SWI calls.

use crate::io::IRQ_VBLANK;
use crate::machine::Gba;
use lift_arm::state::{CPSR_I, MODE_IRQ, MODE_SVC, MODE_SYS};
use lift_gba::codec;

/// Where the interrupt handler returns to inside the BIOS.
const IRQ_RETURN: u32 = 0x138;
/// Stands for the wait loop inside IntrWait.
const WAIT_LOOP: u32 = 0x348;
const HANDLER_PTR: u32 = 0x0300_7ffc;
/// Interrupt flags acknowledged by the game's handler, for IntrWait.
const HANDLER_FLAGS: u32 = 0x0300_7ff8;

fn push(g: &mut Gba, v: u32) {
    g.cpu.r[13] = g.cpu.r[13].wrapping_sub(4);
    g.store32(g.cpu.r[13], v);
}
fn pop(g: &mut Gba) -> u32 {
    let v = g.load32(g.cpu.r[13]);
    g.cpu.r[13] = g.cpu.r[13].wrapping_add(4);
    v
}

/// Take an interrupt, up to the jump into the game's handler.
pub fn enter_irq(g: &mut Gba) {
    let resume = g.cpu.r[15];
    g.cpu.enter_exception(MODE_IRQ, resume.wrapping_add(4));
    for n in [14, 12, 3, 2, 1, 0] {
        push(g, g.cpu.r[n]);
    }
    g.cpu.r[0] = 0x0400_0000;
    g.cpu.r[14] = IRQ_RETURN;
    g.cpu.r[15] = g.load32(HANDLER_PTR) & !3;
}

/// Execution reached an address inside the BIOS.
pub fn step(g: &mut Gba) {
    match g.cpu.r[15] {
        IRQ_RETURN => {
            for n in [0, 1, 2, 3, 12, 14] {
                g.cpu.r[n] = pop(g);
            }
            let to = g.cpu.r[14].wrapping_sub(4);
            exception_return(g, to);
        }
        WAIT_LOOP => {
            let mask = g.cpu.r[1] as u16;
            let flags = g.load16(HANDLER_FLAGS);
            if flags & mask != 0 {
                g.store16(HANDLER_FLAGS, flags & !mask);
                g.cpu.r[14] = pop(g);
                g.cpu.spsr = pop(g);
                exception_return(g, g.cpu.r[14]);
            } else {
                g.sync();
                g.halt();
                g.tick();
            }
        }
        // A null call; the real BIOS would reset the console.
        a => g.crash(&format!("jump to BIOS address {a:#x}")),
    }
}

fn exception_return(g: &mut Gba, to: u32) {
    let t = g.restore_cpsr();
    g.cpu.r[15] = to & if t != 0 { !1 } else { !3 };
}

/// Wait until the game's handler reports one of the interrupts in `mask`.
fn wait(g: &mut Gba, discard_old: bool, mask: u16) {
    if discard_old {
        let flags = g.load16(HANDLER_FLAGS);
        g.store16(HANDLER_FLAGS, flags & !mask);
    }
    g.io.enable_master();
    let ret = g.cpu.r[15];
    g.cpu.enter_exception(MODE_SVC, ret);
    g.cpu.control &= !CPSR_I;
    // Nested calls from an interrupt handler reuse the banked registers.
    push(g, g.cpu.spsr);
    push(g, ret);
    g.cpu.r[1] = mask as u32;
    g.cpu.r[15] = WAIT_LOOP;
}

pub fn call(g: &mut Gba, n: u8) {
    let [r0, r1, r2, r3] = [g.cpu.r[0], g.cpu.r[1], g.cpu.r[2], g.cpu.r[3]];
    match n {
        0x00 => soft_reset(g),
        0x01 => ram_reset(g, r0),
        0x02 => g.halt(),
        // Stop sleeps until a key, cartridge or link interrupt.
        0x03 => g.halt(),
        0x04 => wait(g, r0 != 0, r1 as u16),
        0x05 => wait(g, true, IRQ_VBLANK),
        0x06 => div(g, r0 as i32, r1 as i32),
        0x07 => div(g, r1 as i32, r0 as i32),
        0x08 => g.cpu.r[0] = r0.isqrt(),
        0x09 => g.cpu.r[0] = arctan(r0 as i16 as i32) as u32,
        0x0a => g.cpu.r[0] = arctan2(r0 as i16 as i32, r1 as i16 as i32) as u32,
        0x0b => cpu_set(g, r0, r1, r2),
        0x0c => cpu_fast_set(g, r0, r1, r2),
        0x0d => g.cpu.r[0] = 0xbaae_187f,
        0x0e => bg_affine_set(g, r0, r1, r2),
        0x0f => obj_affine_set(g, r0, r1, r2, r3),
        0x10 => bit_unpack(g, r0, r1, r2),
        0x11 | 0x14 | 0x16 => decompress(g, r0, r1, false),
        0x12 | 0x13 | 0x15 | 0x17 | 0x18 => decompress(g, r0, r1, true),
        0x1f => {
            // Frequency of a MIDI key for a sample recorded at middle C.
            let base = g.load32(r0.wrapping_add(4)) as f64;
            let semitones = 180.0 - r1 as f64 - r2 as f64 / 256.0;
            g.cpu.r[0] = (base / 2f64.powf(semitones / 12.0)) as u32;
        }
        // The bias does not matter here. Few games use the sound driver in the
        // BIOS; most bring their own copy, which needs no help.
        0x19..=0x1e | 0x28..=0x2a => {}
        // MultiBoot: report failure, as with no console attached.
        0x25 => g.cpu.r[0] = 1,
        _ => g.crash(&format!("unknown BIOS call {n:#04x}")),
    }
}

fn soft_reset(g: &mut Gba) {
    let to_ewram = g.load8(0x0300_7ffa) != 0;
    for a in (0x0300_7e00u32..0x0300_8000).step_by(4) {
        g.store32(a, 0);
    }
    g.cpu.set_cpsr(MODE_SYS);
    g.cpu.r[..13].fill(0);
    g.cpu.set_banked_sp(MODE_SVC, 0x0300_7fe0);
    g.cpu.set_banked_sp(MODE_IRQ, 0x0300_7fa0);
    g.cpu.r[13] = 0x0300_7f00;
    g.cpu.r[14] = if to_ewram { 0x0200_0000 } else { 0x0800_0000 };
    g.cpu.r[15] = g.cpu.r[14];
}

fn ram_reset(g: &mut Gba, flags: u32) {
    if flags & 1 != 0 {
        g.ewram.fill(0);
    }
    if flags & 2 != 0 {
        // The stacks at the top survive.
        g.iwram[..0x7e00].fill(0);
    }
    for (bit, region) in [(2, &mut g.ppu.palette[..]), (3, &mut g.ppu.vram[..]), (4, &mut g.ppu.oam[..])] {
        if flags >> bit & 1 != 0 {
            region.fill(0);
        }
    }
    g.ppu.changed = true;
    let mut clear = |bit: u32, from: u32, to: u32| {
        if flags >> bit & 1 != 0 {
            for a in (from..to).step_by(2) {
                g.io_write16(0x0400_0000 + a, 0);
            }
        }
    };
    clear(5, 0x120, 0x130);
    clear(5, 0x134, 0x15a);
    clear(6, 0x060, 0x0a0);
    clear(7, 0x000, 0x060);
    clear(7, 0x0b0, 0x110);
    clear(7, 0x200, 0x20a);
    if flags & 0x80 != 0 {
        for a in [0x20, 0x26, 0x30, 0x36] {
            g.io_write16(0x0400_0000 + a, 0x100);
        }
    }
    // Whatever the flags, the screen is left blank. Games rely on it to write
    // to video registers at once instead of waiting for the next frame.
    g.io_write16(0x0400_0000, 0x80);
}

fn div(g: &mut Gba, n: i32, d: i32) {
    let (q, r) = match d {
        // The real BIOS returns +-1 or hangs.
        0 => (if n < 0 { -1 } else { 1 }, n),
        _ => (n.wrapping_div(d), n.wrapping_rem(d)),
    };
    g.cpu.r[0] = q as u32;
    g.cpu.r[1] = r as u32;
    g.cpu.r[3] = q.unsigned_abs();
}

/// The BIOS polynomial; input and output are 1.14 fixed point.
fn arctan(x: i32) -> i32 {
    let square = -(x.wrapping_mul(x) >> 14);
    let mut p = 0xa9;
    for k in [0x390, 0x91c, 0xfb6, 0x16aa, 0x2081, 0x3651, 0xa2f9] {
        p = (p * square >> 14) + k;
    }
    (x.wrapping_mul(p) >> 16) as i16 as i32
}

/// Full-circle angle in 0..0x10000.
fn arctan2(x: i32, y: i32) -> i32 {
    let ratio = |a: i32, b: i32| arctan((a << 14) / b);
    let angle = match (x, y) {
        (_, 0) => (x < 0) as i32 * 0x8000,
        (0, _) => 0x4000 + (y < 0) as i32 * 0x8000,
        _ if y.abs() <= x.abs() && x > 0 => ratio(y, x),
        _ if y.abs() <= x.abs() => 0x8000 + ratio(y, x),
        _ if y > 0 => 0x4000 - ratio(x, y),
        _ => 0xc000 - ratio(x, y),
    };
    angle & 0xffff
}

fn cpu_set(g: &mut Gba, src: u32, dst: u32, control: u32) {
    let count = control & 0x1f_ffff;
    let fill = control >> 24 & 1 != 0;
    let words = control >> 26 & 1 != 0;
    for i in 0..count {
        let from = if fill { 0 } else { i };
        if words {
            let v = g.load32((src & !3).wrapping_add(4 * from));
            g.store32((dst & !3).wrapping_add(4 * i), v);
        } else {
            let v = g.load16((src & !1).wrapping_add(2 * from));
            g.store16((dst & !1).wrapping_add(2 * i), v);
        }
    }
}

fn cpu_fast_set(g: &mut Gba, src: u32, dst: u32, control: u32) {
    // Works in blocks of eight words.
    let count = (control & 0x1f_ffff).next_multiple_of(8);
    cpu_set(g, src, dst, control & 1 << 24 | 1 << 26 | count);
}

/// 1.14 sine and cosine of an angle whose top byte counts.
fn sin_cos(angle: u16) -> (i32, i32) {
    let a = (angle >> 8) as f64 * std::f64::consts::TAU / 256.0;
    ((a.sin() * 16384.0).round() as i32, (a.cos() * 16384.0).round() as i32)
}

fn matrix(sx: i32, sy: i32, angle: u16) -> [i32; 4] {
    let (sin, cos) = sin_cos(angle);
    [sx * cos >> 14, -(sx * sin) >> 14, sy * sin >> 14, sy * cos >> 14]
}

fn bg_affine_set(g: &mut Gba, src: u32, dst: u32, count: u32) {
    for i in 0..count {
        let (s, d) = (src.wrapping_add(20 * i), dst.wrapping_add(16 * i));
        let (cx, cy) = (g.load32(s) as i32, g.load32(s + 4) as i32);
        let half = |g: &mut Gba, o| g.load16(s + o) as i16 as i32;
        let (dx, dy, sx, sy) = (half(g, 8), half(g, 10), half(g, 12), half(g, 14));
        let m = matrix(sx, sy, g.load16(s + 16));
        for (k, v) in (0u32..).zip(m) {
            g.store16(d + 2 * k, v as u16);
        }
        g.store32(d + 8, cx.wrapping_sub(m[0] * dx + m[1] * dy) as u32);
        g.store32(d + 12, cy.wrapping_sub(m[2] * dx + m[3] * dy) as u32);
    }
}

fn obj_affine_set(g: &mut Gba, src: u32, dst: u32, count: u32, stride: u32) {
    for i in 0..count {
        let s = src.wrapping_add(8 * i);
        let (sx, sy) = (g.load16(s) as i16 as i32, g.load16(s + 2) as i16 as i32);
        let m = matrix(sx, sy, g.load16(s + 4));
        for (k, v) in (0u32..).zip(m) {
            g.store16(dst.wrapping_add((4 * i + k) * stride), v as u16);
        }
    }
}

fn bit_unpack(g: &mut Gba, src: u32, dst: u32, info: u32) {
    let len = g.load16(info) as u32;
    let (from, to) = (g.load8(info + 2) as u32, g.load8(info + 3) as u32);
    let offset = g.load32(info + 4);
    if !matches!(from, 1 | 2 | 4 | 8) || !matches!(to, 1 | 2 | 4 | 8 | 16 | 32) {
        return;
    }
    let (mut out, mut have, mut d) = (0u32, 0, dst);
    for i in 0..len {
        let byte = g.load8(src.wrapping_add(i)) as u32;
        for shift in (0..8).step_by(from as usize) {
            let mut v = byte >> shift & ((1 << from) - 1);
            // Bit 31 applies the offset to zero values as well.
            if v != 0 || offset >> 31 != 0 {
                v = v.wrapping_add(offset & 0x7fff_ffff);
            }
            out |= v << have;
            have += to;
            if have == 32 {
                g.store32(d, out);
                (out, have, d) = (0, 0, d.wrapping_add(4));
            }
        }
    }
}

fn decompress(g: &mut Gba, src: u32, dst: u32, halfwords: bool) {
    let Some(d) = codec::decode(&mut |a| g.load8(a), src) else {
        return g.crash(&format!("BIOS asked to decompress unrecognised data at {src:#010x}"));
    };
    if halfwords {
        for (a, v) in (dst..).step_by(2).zip(d.data.chunks(2)) {
            g.store16(a, u16::from_le_bytes([v[0], *v.get(1).unwrap_or(&0)]));
        }
    } else {
        for (a, v) in (dst..).zip(d.data) {
            g.store8(a, v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles() {
        for (x, y, want) in
            [(1, 0, 0), (1, 1, 0x2000), (0, 1, 0x4000), (-1, 0, 0x8000), (0, -1, 0xc000), (1, -1, 0xe000)]
        {
            let got = arctan2(x * 1000, y * 1000);
            let diff = (got - want) as i16;
            assert!(diff.abs() <= 8, "({x}, {y}): {got:#x}");
        }
        assert_eq!(matrix(0x100, 0x100, 0), [0x100, 0, 0, 0x100]);
        assert_eq!(matrix(0x100, 0x200, 0x4000), [0, -0x100, 0x200, 0]);
    }
}
