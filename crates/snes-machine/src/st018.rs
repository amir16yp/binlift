//! The ST018: an ARMv3 processor on the cartridge of one shogi game, talking
//! to the console through a byte in each direction.
//!
//! Its program and tables are inside the chip, so they come from a firmware
//! dump of 128K and 32K. Code in that program is recompiled; what it runs from
//! its own RAM is interpreted. The registers and modes are those of
//! `lift-arm`.

use lift_arm::ArmState;
use lift_runtime::chip::{Chip, Code, Step};
use std::ffi::c_void;

const PROGRAM: usize = 0x2_0000;
const TABLES: usize = 0x8000;
const RAM: usize = 0x4000;
/// Longer stretches of code are split.
const LONGEST: usize = 64;
/// Instruction times it takes to come out of reset.
const BOOT: u32 = 0x1_0000;

pub struct Firmware {
    program: Vec<u8>,
    tables: Vec<u8>,
}

impl Firmware {
    pub fn parse(dump: &[u8]) -> Option<Firmware> {
        (dump.len() == PROGRAM + TABLES)
            .then(|| Firmware { program: dump[..PROGRAM].to_vec(), tables: dump[PROGRAM..].to_vec() })
    }

    fn word(&self, at: usize) -> u32 {
        self.program.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
    }
}

#[derive(Clone, PartialEq)]
pub struct St018 {
    cpu: ArmState,
    ram: Vec<u8>,
    /// The bytes on their way to the console and from it.
    to_console: Option<u8>,
    to_chip: Option<u8>,
    signal: bool,
    /// Held in reset by the console.
    held: bool,
    /// Instruction times left until it is ready.
    boot: u32,
    landed: bool,
}

impl Default for St018 {
    fn default() -> St018 {
        let mut s = St018 {
            cpu: ArmState::default(),
            ram: vec![0; RAM],
            to_console: None,
            to_chip: None,
            signal: false,
            held: false,
            boot: BOOT,
            landed: true,
        };
        s.reset();
        s
    }
}

impl St018 {
    fn reset(&mut self) {
        self.cpu = ArmState::default();
        self.cpu.set_cpsr(0xd3);
        (self.to_console, self.to_chip, self.signal) = (None, None, false);
        (self.boot, self.landed) = (BOOT, true);
    }

    fn status(&self) -> u8 {
        self.to_console.is_some() as u8
            | (self.signal as u8) << 2
            | (self.to_chip.is_some() as u8) << 3
            | ((self.boot == 0) as u8) << 7
    }

    /// The console reads `$3800` to `$38FF`.
    pub fn console_read(&mut self, a: u32) -> u8 {
        match a & 6 {
            0 => self.to_console.take().unwrap_or(0),
            2 => {
                self.signal = false;
                0
            }
            4 => self.status(),
            _ => 0,
        }
    }

    pub fn console_write(&mut self, a: u32, v: u8) {
        match a & 6 {
            2 => self.to_chip = Some(v),
            4 => {
                let hold = v & 1 != 0;
                if hold && !self.held {
                    self.reset();
                }
                self.held = hold;
            }
            _ => {}
        }
    }

    /// Time passing before it starts.
    pub fn starting(&mut self, count: u64) -> u64 {
        if self.held {
            return count;
        }
        let used = count.min(self.boot as u64);
        self.boot -= used as u32;
        used
    }

    fn load8(&mut self, f: &Firmware, a: u32) -> u8 {
        match a >> 29 {
            0 => f.program[a as usize & (PROGRAM - 1)],
            2 => match a & 0x3f {
                0x10 => self.to_chip.take().unwrap_or(0),
                0x20 => self.status(),
                _ => 0,
            },
            3 => (0x4040_4001u32 >> (8 * (a & 3))) as u8,
            5 => f.tables[a as usize & (TABLES - 1)],
            7 => self.ram[a as usize & (RAM - 1)],
            _ => 0,
        }
    }

    fn load32(&mut self, f: &Firmware, a: u32) -> u32 {
        let a = a & !3;
        if a >> 29 == 2 {
            return self.load8(f, a) as u32;
        }
        u32::from_le_bytes([0, 1, 2, 3].map(|n| self.load8(f, a + n)))
    }

    fn store8(&mut self, a: u32, v: u8) {
        match a >> 29 {
            2 => match a & 0x3f {
                0x00 => self.to_console = Some(v),
                0x10 => self.signal = true,
                // The other registers set a timer that nothing is known to
                // wait for.
                _ => {}
            },
            7 => self.ram[a as usize & (RAM - 1)] = v,
            _ => {}
        }
    }

    fn store32(&mut self, a: u32, v: u32) {
        let a = a & !3;
        if a >> 29 == 2 {
            return self.store8(a, v as u8);
        }
        for (n, b) in v.to_le_bytes().into_iter().enumerate() {
            self.store8(a + n as u32, b);
        }
    }

    fn passes(&self, condition: u32) -> bool {
        let c = &self.cpu;
        let (n, z, carry, v) = (c.n != 0, c.z != 0, c.c != 0, c.v != 0);
        let yes = match condition >> 1 {
            0 => z,
            1 => carry,
            2 => n,
            3 => v,
            4 => carry && !z,
            5 => n == v,
            6 => !z && n == v,
            _ => return condition == 14,
        };
        yes != (condition & 1 != 0)
    }

    /// A register as an operand: the program counter reads ahead.
    fn operand(&self, n: u32, ahead: u32) -> u32 {
        if n == 15 {
            self.cpu.r[15].wrapping_add(ahead)
        } else {
            self.cpu.r[n as usize]
        }
    }

    /// A register after its shift, and the bit that fell out.
    fn shifted(&self, w: u32) -> (u32, bool) {
        let by_register = w & 0x10 != 0;
        let v = self.operand(w & 15, if by_register { 8 } else { 4 });
        let carry = self.cpu.c != 0;
        let kind = w >> 5 & 3;
        let mut by = if by_register { self.operand(w >> 8 & 15, 8) & 0xff } else { w >> 7 & 31 };
        if by == 0 {
            if by_register || kind == 0 {
                return (v, carry);
            }
            if kind == 3 {
                return (v >> 1 | (carry as u32) << 31, v & 1 != 0);
            }
            by = 32;
        }
        match kind {
            0 => (if by < 32 { v << by } else { 0 }, by <= 32 && v >> (32 - by) & 1 != 0),
            1 => (if by < 32 { v >> by } else { 0 }, by <= 32 && v >> (by - 1) & 1 != 0),
            2 => ((v as i32 >> by.min(31)) as u32, v >> (by - 1).min(31) & 1 != 0),
            _ => {
                let out = v.rotate_right(by & 31);
                (out, out >> 31 != 0)
            }
        }
    }

    fn set_nz(&mut self, v: u32) {
        (self.cpu.n, self.cpu.z) = ((v >> 31) as u8, (v == 0) as u8);
    }

    fn exception(&mut self, mode: u32, vector: u32) {
        let back = self.cpu.r[15];
        self.cpu.enter_exception(mode, back);
        self.cpu.r[15] = vector;
    }

    fn data_processing(&mut self, w: u32) {
        let (opcode, set) = (w >> 21 & 15, w & 0x10_0000 != 0);
        let (b, shift_carry) = if w & 0x200_0000 != 0 {
            let rotate = (w >> 8 & 15) * 2;
            let v = (w & 0xff).rotate_right(rotate);
            (v, if rotate == 0 { self.cpu.c != 0 } else { v >> 31 != 0 })
        } else {
            self.shifted(w)
        };
        let late = w & 0x200_0000 == 0 && w & 0x10 != 0;
        let a = self.operand(w >> 16 & 15, if late { 8 } else { 4 });
        let carry = self.cpu.c as u32;
        // The arithmetic operations are all one addition.
        let sum = match opcode {
            2 | 10 => Some((a, !b, 1)),
            3 => Some((b, !a, 1)),
            4 | 11 => Some((a, b, 0)),
            5 => Some((a, b, carry)),
            6 => Some((a, !b, carry)),
            7 => Some((b, !a, carry)),
            _ => None,
        };
        let (result, flags) = match sum {
            Some((x, y, c)) => {
                let wide = x as u64 + y as u64 + c as u64;
                let r = wide as u32;
                (r, (wide >> 32 != 0, Some((!(x ^ y) & (x ^ r)) >> 31 != 0)))
            }
            None => {
                let r = match opcode {
                    0 | 8 => a & b,
                    1 | 9 => a ^ b,
                    12 => a | b,
                    13 => b,
                    14 => a & !b,
                    _ => !b,
                };
                (r, (shift_carry, None))
            }
        };
        let to = (w >> 12 & 15) as usize;
        let writes = !(8..=11).contains(&opcode);
        if set && to == 15 && writes {
            self.cpu.restore_cpsr();
        } else if set {
            self.set_nz(result);
            self.cpu.c = flags.0 as u8;
            if let Some(v) = flags.1 {
                self.cpu.v = v as u8;
            }
        }
        if writes {
            self.cpu.r[to] = if to == 15 { result & !3 } else { result };
        }
    }

    fn single(&mut self, f: &Firmware, w: u32) {
        let (pre, up, byte, write, load) = (w >> 24 & 1 != 0, w >> 23 & 1 != 0, w >> 22 & 1 != 0, w >> 21 & 1 != 0, w >> 20 & 1 != 0);
        let offset = if w & 0x200_0000 != 0 { self.shifted(w).0 } else { w & 0xfff };
        let (base, data) = ((w >> 16 & 15) as usize, (w >> 12 & 15) as usize);
        let from = self.operand(base as u32, 4);
        let to = if up { from.wrapping_add(offset) } else { from.wrapping_sub(offset) };
        let at = if pre { to } else { from };
        let value = self.operand(data as u32, 8);
        let writes_back = (!pre || write) && base != 15;
        if load {
            let v = if byte { self.load8(f, at) as u32 } else { self.load32(f, at).rotate_right((at & 3) * 8) };
            if writes_back {
                self.cpu.r[base] = to;
            }
            self.cpu.r[data] = if data == 15 { v & !3 } else { v };
        } else {
            if byte {
                self.store8(at, value as u8);
            } else {
                self.store32(at, value);
            }
            if writes_back {
                self.cpu.r[base] = to;
            }
        }
    }

    fn block_transfer(&mut self, f: &Firmware, w: u32) {
        let (pre, up, special, write, load) = (w >> 24 & 1 != 0, w >> 23 & 1 != 0, w >> 22 & 1 != 0, w >> 21 & 1 != 0, w >> 20 & 1 != 0);
        let base = (w >> 16 & 15) as usize;
        let count = (w & 0xffff).count_ones() * 4;
        let from = self.cpu.r[base];
        let after = if up { from.wrapping_add(count) } else { from.wrapping_sub(count) };
        let mut at = if up { from } else { after };
        if pre == up {
            at = at.wrapping_add(4);
        }
        // Without the program counter, the special form moves the user's registers.
        let user = special && !(load && w & 0x8000 != 0);
        let first = (w & 0xffff).trailing_zeros() as usize;
        if write && load {
            self.cpu.r[base] = after;
        }
        for n in 0..16 {
            if w >> n & 1 == 0 {
                continue;
            }
            if load {
                let v = self.load32(f, at);
                if user {
                    *self.cpu.user_reg(n) = v;
                } else {
                    self.cpu.r[n] = if n == 15 { v & !3 } else { v };
                }
            } else {
                let v = match n {
                    15 => self.cpu.r[15].wrapping_add(8),
                    _ if n == base && write && n != first => after,
                    _ if user => *self.cpu.user_reg(n),
                    _ => self.cpu.r[n],
                };
                self.store32(at, v);
            }
            at = at.wrapping_add(4);
        }
        if write && !load {
            self.cpu.r[base] = after;
        }
        if special && load && w & 0x8000 != 0 {
            self.cpu.restore_cpsr();
        }
    }

    /// Execute one instruction with `H` in bits 27 to 20, the program counter
    /// being at it.
    #[inline]
    fn execute<const H: u8>(&mut self, f: &Firmware, w: u32) -> bool {
        self.landed = false;
        let next = self.cpu.r[15].wrapping_add(4);
        self.cpu.r[15] = next;
        if !self.passes(w >> 28) {
            return false;
        }
        match H >> 5 {
            0 | 1 => {
                if H >> 5 == 0 && w & 0x90 == 0x90 {
                    let (d, n, s, m) = ((w >> 16 & 15) as usize, (w >> 12 & 15) as usize, (w >> 8 & 15) as usize, (w & 15) as usize);
                    if H & 0xfc == 0 && w & 0x60 == 0 {
                        let add = if H & 2 != 0 { self.cpu.r[n] } else { 0 };
                        let v = self.cpu.r[m].wrapping_mul(self.cpu.r[s]).wrapping_add(add);
                        self.cpu.r[d] = v;
                        if H & 1 != 0 {
                            self.set_nz(v);
                        }
                    } else if H & 0xfb == 0x10 && w & 0x60 == 0 {
                        // Exchange a register with memory.
                        let (at, value) = (self.cpu.r[d], self.cpu.r[m]);
                        if H & 4 != 0 {
                            let old = self.load8(f, at);
                            self.store8(at, value as u8);
                            self.cpu.r[n] = old as u32;
                        } else {
                            let old = self.load32(f, at).rotate_right((at & 3) * 8);
                            self.store32(at, value);
                            self.cpu.r[n] = old;
                        }
                    } else {
                        self.exception(0x1b, 4);
                    }
                } else if H & 0xfb == 0x10 && w & 0xf0 == 0 {
                    // MRS
                    self.cpu.r[(w >> 12 & 15) as usize] = self.cpu.mrs(H & 4 != 0);
                } else if (H & 0xfb == 0x12 && w & 0xf0 == 0) || H & 0xfb == 0x32 {
                    // MSR
                    let v = if H & 0x20 != 0 { (w & 0xff).rotate_right((w >> 8 & 15) * 2) } else { self.cpu.r[(w & 15) as usize] };
                    let mask = (0..4).filter(|n| w >> (16 + n) & 1 != 0).fold(0, |m, n| m | 0xff << (8 * n));
                    self.cpu.msr(H & 4 != 0, mask, v);
                } else {
                    self.data_processing(w);
                }
            }
            2 => self.single(f, w),
            3 if w & 0x10 == 0 => self.single(f, w),
            4 => self.block_transfer(f, w),
            5 => {
                if H & 0x10 != 0 {
                    self.cpu.r[14] = next;
                }
                let offset = ((w << 8) as i32 >> 6) as u32;
                self.cpu.r[15] = next.wrapping_add(4).wrapping_add(offset);
            }
            7 if H & 0x10 != 0 => self.exception(0x13, 8),
            // There are no coprocessors.
            _ => self.exception(0x1b, 4),
        }
        self.landed = self.cpu.r[15] != next;
        self.landed
    }
}

/// # Safety
/// `c` must point to an [`St018`] and `f` to its [`Firmware`].
unsafe extern "C" fn step<const H: u8>(c: *mut c_void, f: *const c_void, w: u32) -> bool {
    (*(c as *mut St018)).execute::<H>(&*(f as *const Firmware), w)
}

macro_rules! row {
    ($($h:literal)*) => {
        [$(
            step::<{ $h }>, step::<{ $h + 1 }>, step::<{ $h + 2 }>, step::<{ $h + 3 }>,
            step::<{ $h + 4 }>, step::<{ $h + 5 }>, step::<{ $h + 6 }>, step::<{ $h + 7 }>,
            step::<{ $h + 8 }>, step::<{ $h + 9 }>, step::<{ $h + 10 }>, step::<{ $h + 11 }>,
            step::<{ $h + 12 }>, step::<{ $h + 13 }>, step::<{ $h + 14 }>, step::<{ $h + 15 }>,
        )*]
    };
}

/// The code of each kind of instruction, for the generated code to call.
#[no_mangle]
pub static blrt_st018_steps: [Step; 256] = row!(
    0x00 0x10 0x20 0x30 0x40 0x50 0x60 0x70 0x80 0x90 0xa0 0xb0 0xc0 0xd0 0xe0 0xf0
);

impl Chip for St018 {
    type Env = Firmware;
    const KIND: u32 = 4;
    const NAME: &'static str = "ST018";

    fn running(&self) -> bool {
        !self.held && self.boot == 0
    }

    fn position(&self, _: &Firmware) -> Option<usize> {
        let pc = self.cpu.r[15] as usize;
        (pc < PROGRAM).then_some(pc)
    }

    fn step(&mut self, f: &Firmware) {
        let pc = self.cpu.r[15];
        let w = if pc >> 29 == 7 {
            let at = pc as usize & (RAM - 4);
            u32::from_le_bytes(self.ram[at..at + 4].try_into().unwrap())
        } else {
            f.word(pc as usize & (PROGRAM - 4))
        };
        // SAFETY: the pointers are to the types the table is for.
        unsafe { blrt_st018_steps[(w >> 20) as usize & 0xff](self as *mut St018 as *mut c_void, f as *const Firmware as *const c_void, w) };
    }

    fn landed(&self) -> bool {
        self.landed
    }
}

/// The block at `start` of the program ROM.
pub fn decode(f: &Firmware, start: usize) -> Code {
    let (mut instructions, mut next) = (vec![], vec![]);
    let mut at = start;
    while at + 4 <= PROGRAM {
        let w = f.word(at);
        instructions.push((w >> 20 & 0xff, w, at));
        at += 4;
        let conditional = w >> 28 != 14;
        let leaves = match w >> 25 & 7 {
            5 => {
                let offset = ((w << 8) as i32 >> 6) as isize;
                next.extend((at + 4).checked_add_signed(offset));
                // A call comes back.
                if w & 0x100_0000 != 0 {
                    next.push(at);
                }
                true
            }
            0 | 1 => w >> 12 & 15 == 15 && !(8..=11).contains(&(w >> 21 & 15)) && w & 0xf0 != 0x90,
            2 | 3 => w & 0x10_0000 != 0 && w >> 12 & 15 == 15,
            4 => w & 0x10_8000 == 0x10_8000,
            7 => {
                next.push(at);
                true
            }
            _ => false,
        };
        if leaves {
            if conditional {
                next.push(at);
            }
            break;
        }
        if instructions.len() >= LONGEST {
            next.push(at);
            break;
        }
    }
    next.retain(|&n| n + 4 <= PROGRAM);
    Code { instructions, next }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn firmware(code: &[u32]) -> Firmware {
        let mut dump = vec![0; PROGRAM + TABLES];
        for (n, w) in code.iter().enumerate() {
            dump[n * 4..n * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
        Firmware::parse(&dump).unwrap()
    }

    #[test]
    fn answers_the_console() {
        // Wait for a byte, give back twice it plus one.
        let f = firmware(&[
            0xe3a0_0101, 0xe5d0_1020, 0xe311_0008, 0x0aff_fffc, 0xe5d0_1010, 0xe081_1001, 0xe281_1001, 0xe5c0_1000, 0xeaff_fff7,
        ]);
        let mut s = St018::default();
        assert_eq!(s.starting(1 << 20), BOOT as u64);
        assert_eq!(s.console_read(0x3804), 0x80);
        s.console_write(0x3802, 20);
        for _ in 0..50 {
            s.step(&f);
        }
        assert_eq!(s.console_read(0x3804), 0x81);
        assert_eq!(s.console_read(0x3800), 41);
        assert_eq!(decode(&f, 4).next, [4, 16]);
    }

    #[test]
    fn stacks_and_subtracts() {
        let f = firmware(&[
            0xe3a0_d20e, // mov sp, #0xe0000000
            0xe28d_dc01, // add sp, sp, #0x100
            0xe3a0_0007, // mov r0, #7
            0xe3a0_1009, // mov r1, #9
            0xe92d_0003, // stmfd sp!, {r0, r1}
            0xe8bd_000c, // ldmfd sp!, {r2, r3}
            0xe052_4003, // subs r4, r2, r3
            0xe004_0293, // mul r4, r3, r2
        ]);
        let mut s = St018::default();
        for _ in 0..7 {
            s.step(&f);
        }
        assert_eq!((s.cpu.r[4], s.cpu.n, s.cpu.c, s.cpu.r[13]), (-2i32 as u32, 1, 0, 0xe000_0100));
        s.step(&f);
        assert_eq!(s.cpu.r[4], 63);
    }
}
