//! Microprograms of the vector units. Each instruction is a pair: an upper one,
//! which is encoded like the macro instructions and shares their arithmetic,
//! and a lower one for integers, memory, branches and the slower operations.
//!
//! Modelled of the pipeline: the delay of branches, the time divisions take
//! before `q` changes, and the four instructions before flags can be read.

use super::state::State;

/// Longest a microprogram runs before it is taken to never end.
const LIMIT: u32 = 1 << 20;

/// What a vector unit keeps beside the registers that macro instructions see.
#[derive(Clone, Default)]
pub struct Micro {
    /// The next instruction, counted in pairs.
    pub pc: u32,
    p: u32,
    random: u32,
    /// The flags of the last four instructions.
    mac: [u32; 4],
    clip: [u32; 4],
    age: usize,
    /// A result on its way to `q`, and the instructions until it is there.
    q: Option<(u32, u32)>,
}

/// What a microprogram is run with.
pub struct Call<'a> {
    /// Pairs of a lower and an upper word.
    pub code: &'a [u32],
    pub top: u16,
    pub itop: u16,
    /// `xgkick`: data memory, and the quadword where a packet starts.
    pub kick: &'a mut dyn FnMut(&[u32], u32),
}

fn number(x: u32) -> f32 {
    // Neither denormals nor infinities exist on the vector units.
    match x >> 23 & 0xff {
        0 => f32::from_bits(x & 0x8000_0000),
        0xff => f32::from_bits(x & 0x8000_0000 | 0x7f7f_ffff),
        _ => f32::from_bits(x),
    }
}

impl State {
    /// Run a microprogram of this unit from `m.pc` until it ends. False if it
    /// does not, or has an instruction that is not known.
    pub fn run_micro(&mut self, m: &mut Micro, mut call: Call) -> bool {
        let pairs = call.code.len() / 2;
        // Where a taken branch goes after the next instruction, and whether
        // that is the last.
        let (mut target, mut ending) = (None, false);
        let mut known = true;
        for _ in 0..LIMIT {
            let at = m.pc as usize % pairs;
            let (lower, upper) = (call.code[2 * at], call.code[2 * at + 1]);
            m.pc = (at as u32 + 1) % pairs as u32;
            if let Some((value, left)) = m.q {
                m.q = if left > 1 {
                    Some((value, left - 1))
                } else {
                    self.q = value;
                    None
                };
            }
            // The flags that the lower instruction sees.
            let (mac, clip) = (m.mac[m.age], m.clip[m.age]);
            let delayed = target.take();

            // The upper instruction; with the `i` bit the lower word is a number.
            let immediate = upper >> 31 != 0;
            let funct = upper & 63;
            let code = if funct >= 60 { upper >> 4 & 0x7c | upper & 3 } else { funct };
            // The register it writes, which the lower one reads as it was, and
            // whose own write loses.
            let writes = match (funct >= 60, code) {
                (true, 16..=23 | 29) => upper >> 16 & 31,
                (true, _) => 0,
                (false, _) => upper >> 6 & 31,
            } as usize;
            let before = self.vf[writes];
            known &= funct >= 60 && code == 47 || self.vu(upper & 0x01ff_ffff);
            let after = std::mem::replace(&mut self.vf[writes], before);

            if immediate {
                self.vf[writes] = after;
                self.i = lower;
            } else {
                let branch = self.lower(m, lower, mac, clip, &mut call, &mut known);
                if writes != 0 {
                    self.vf[writes] = after;
                }
                target = branch;
            }

            m.mac[m.age] = self.mac;
            m.clip[m.age] = self.clip;
            m.age = (m.age + 1) % 4;

            if let Some(target) = delayed {
                m.pc = target % pairs as u32;
            }
            if ending {
                if let Some((value, _)) = m.q.take() {
                    self.q = value;
                }
                return known;
            }
            ending = upper >> 30 & 1 != 0;
        }
        false
    }

    /// A lower instruction. Gives where it branches to.
    fn lower(&mut self, m: &mut Micro, w: u32, mac: u32, clip: u32, call: &mut Call, known: &mut bool) -> Option<u32> {
        let (it, is) = (w >> 16 & 15, w >> 11 & 15);
        let (ft, fs) = ((w >> 16 & 31) as usize, (w >> 11 & 31) as usize);
        let lanes = |n: usize| w >> (24 - n) & 1 != 0;
        let offset = ((w as i32) << 21 >> 21) as u32;
        let relative = m.pc.wrapping_add(offset);
        let long = (w >> 10 & 0x7800 | w & 0x7ff) as u16;
        let status_bits = w >> 10 & 0x800 | w & 0x7ff;
        let (s, t) = (self.vi[is as usize], self.vi[it as usize]);
        let quad = |s: &State, base: u16| (base as u32).wrapping_add(offset) as usize & s.vumask as usize;
        match w >> 25 {
            // lq and sq.
            0x00 => {
                let at = quad(self, s) * 4;
                for n in (0..4).filter(|&n| lanes(n) && ft != 0) {
                    self.vf[ft][n] = self.vumem[at + n];
                }
            }
            0x01 => {
                let at = quad(self, t) * 4;
                for n in (0..4).filter(|&n| lanes(n)) {
                    self.vumem[at + n] = self.vf[fs][n];
                }
            }
            // ilw and isw.
            0x04 => {
                let at = quad(self, s) * 4;
                if let Some(n) = (0..4).find(|&n| lanes(n)) {
                    self.set_vi(it, self.vumem[at + n] as u16);
                }
            }
            0x05 => {
                let at = quad(self, s) * 4;
                for n in (0..4).filter(|&n| lanes(n)) {
                    self.vumem[at + n] = t as u32;
                }
            }
            0x08 => self.set_vi(it, s.wrapping_add(long)),
            0x09 => self.set_vi(it, s.wrapping_sub(long)),
            // The clipping flags.
            0x10 => self.set_vi(1, (clip == w & 0xff_ffff) as u16),
            0x11 => self.clip = w & 0xff_ffff,
            0x12 => self.set_vi(1, (clip & w & 0xff_ffff != 0) as u16),
            0x13 => self.set_vi(1, ((clip | w) & 0xff_ffff == 0xff_ffff) as u16),
            0x1c => self.set_vi(it, (clip & 0xfff) as u16),
            // The status flags: those of now and those that stay.
            0x14 => self.set_vi(it, (status(mac) == status_bits) as u16),
            0x15 => {}
            0x16 => self.set_vi(it, (status(mac) & status_bits) as u16),
            0x17 => self.set_vi(it, (status(mac) | status_bits) as u16),
            // The flags of each lane.
            0x18 => self.set_vi(it, (mac == s as u32) as u16),
            0x1a => self.set_vi(it, mac as u16 & s),
            0x1b => self.set_vi(it, mac as u16 | s),
            // Branches.
            0x20 => return Some(relative),
            0x21 => {
                self.set_vi(it, m.pc as u16 + 1);
                return Some(relative);
            }
            0x24 => return Some(s as u32),
            0x25 => {
                self.set_vi(it, m.pc as u16 + 1);
                return Some(s as u32);
            }
            0x28 => return (s == t).then_some(relative),
            0x29 => return (s != t).then_some(relative),
            0x2c => return ((s as i16) < 0).then_some(relative),
            0x2d => return (s as i16 > 0).then_some(relative),
            0x2e => return (s as i16 <= 0).then_some(relative),
            0x2f => return (s as i16 >= 0).then_some(relative),
            0x40 => self.special(m, w, call, known),
            _ => *known = false,
        }
        None
    }

    fn special(&mut self, m: &mut Micro, w: u32, call: &mut Call, known: &mut bool) {
        let (it, is) = (w >> 16 & 15, w >> 11 & 15);
        let (ft, fs) = ((w >> 16 & 31) as usize, (w >> 11 & 31) as usize);
        let lanes = |n: usize| w >> (24 - n) & 1 != 0;
        let v = self.vf[fs].map(number);
        let lane = v[(w >> 21 & 3) as usize];
        let square = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        let inverse = |x: f32| if x == 0.0 { f32::MAX } else { 1.0 / x };
        let code = if w & 63 >= 60 { w >> 4 & 0x7c | w & 3 } else { 0 };
        let p = match code {
            // Those that the macro instructions have too.
            0 | 48..=55 | 60 | 61 => return *known &= self.vu(w & 0x01ff_ffff),
            // div, sqrt and rsqrt: `q` changes when they are done.
            56..=58 => {
                if let Some((value, _)) = m.q.take() {
                    self.q = value;
                }
                let old = self.q;
                *known &= self.vu(w & 0x01ff_ffff);
                m.q = Some((std::mem::replace(&mut self.q, old), if code == 58 { 13 } else { 7 }));
                return;
            }
            // waitq.
            59 => {
                if let Some((value, _)) = m.q.take() {
                    self.q = value;
                }
                return;
            }
            // ilwr and iswr.
            62 => {
                let at = (self.vi[is as usize] as usize & self.vumask as usize) * 4;
                if let Some(n) = (0..4).find(|&n| lanes(n)) {
                    self.set_vi(it, self.vumem[at + n] as u16);
                }
                return;
            }
            63 => {
                let at = (self.vi[is as usize] as usize & self.vumask as usize) * 4;
                for n in (0..4).filter(|&n| lanes(n)) {
                    self.vumem[at + n] = self.vi[it as usize] as u32;
                }
                return;
            }
            // The random numbers: a shift register of 23 bits.
            64..=67 => {
                let bits = self.vf[fs][(w >> 21 & 3) as usize] & 0x7f_ffff;
                match code {
                    66 => m.random = bits,
                    67 => m.random ^= bits,
                    _ => {
                        if code == 64 {
                            let feed = (m.random >> 4 ^ m.random >> 22) & 1;
                            m.random = (m.random << 1 | feed) & 0x7f_ffff;
                        }
                        for n in (0..4).filter(|&n| lanes(n) && ft != 0) {
                            self.vf[ft][n] = 0x3f80_0000 | m.random;
                        }
                    }
                }
                return;
            }
            // mfp.
            100 => {
                for n in (0..4).filter(|&n| lanes(n) && ft != 0) {
                    self.vf[ft][n] = m.p;
                }
                return;
            }
            104 => return self.set_vi(it, call.top),
            105 => return self.set_vi(it, call.itop),
            // xgkick.
            108 => return (call.kick)(&self.vumem, self.vi[is as usize] as u32),
            // waitp: there is nothing to wait for.
            123 => return,
            112 => square,
            113 => inverse(square),
            114 => square.sqrt(),
            115 => inverse(square.sqrt()),
            116 => (v[1] / v[0]).atan(),
            117 => (v[2] / v[0]).atan(),
            118 => v.iter().sum(),
            120 => lane.abs().sqrt(),
            121 => inverse(lane.abs().sqrt()),
            122 => inverse(lane),
            124 => lane.sin(),
            125 => lane.atan(),
            126 => (-lane).exp(),
            _ => return *known = false,
        };
        m.p = p.to_bits();
    }
}

/// The status flags that go with the flags of each lane.
fn status(mac: u32) -> u32 {
    (0..4).fold(0, |all, n| all | ((mac >> (4 * n) & 15 != 0) as u32) << n)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The upper word that does nothing.
    const NOP: u32 = 0x0000_02ff;
    const END: u32 = 1 << 30;

    #[test]
    fn a_loop_adds_and_kicks() {
        let lower = |op: u32, it: u32, is: u32, imm: i32| op << 25 | it << 16 | is << 11 | imm as u32 & 0x7ff;
        let special = |code: u32, ft: u32, fs: u32| 0x40 << 25 | 0xf << 21 | ft << 16 | fs << 11 | (code & 0x7c) << 4 | 0x3c | code & 3;
        let still = special(48, 0, 0);
        // vf2 = vf2 + vf1, three times over.
        let add = 0xf << 21 | 1 << 16 | 2 << 11 | 2 << 6 | 40;
        let code = [
            [lower(0x08, 1, 0, 3), NOP],
            // vf1 = data[0].
            [0x0f << 21 | 1 << 16, NOP],
            [still, add],
            [0x40 << 25 | 1 << 16 | 1 << 11 | 0x1f << 6 | 0x32, NOP],
            [lower(0x29, 1, 0, -3), NOP],
            [still, NOP],
            // data[1] = vf2, and send from there.
            [lower(0x01, 0, 2, 1) | 0xf << 21, NOP],
            [special(108, 0, 0), NOP | END],
            [still, NOP],
        ]
        .concat();
        let mut s = State::default();
        s.vumem[..4].copy_from_slice(&[1.0f32, 2.0, 3.0, 4.0].map(f32::to_bits));
        let mut kicked = vec![];
        let call = Call { code: &code, top: 0, itop: 0, kick: &mut |_, at| kicked.push(at) };
        assert!(s.run_micro(&mut Micro::default(), call));
        assert_eq!(&s.vumem[4..8], &[3.0f32, 6.0, 9.0, 12.0].map(f32::to_bits));
    }
}
