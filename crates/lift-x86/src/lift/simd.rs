//! MMX, SSE and AVX. A vector value is a list of 64-bit quads, lowest first:
//! one for MMX, two for XMM, four for YMM. Most operations work on each 128-bit
//! lane by itself.

use super::*;
use crate::simd::Shape;

const LOW: u64 = 0xffff_ffff;

impl Ctx<'_> {
    fn vector(&mut self, a: Arg) -> Vec<Val> {
        match a {
            Arg::Reg(Reg { class: class @ (RegClass::Xmm | RegClass::Ymm), num }) => {
                let n = if class == RegClass::Ymm { 4 } else { 2 };
                (0..n).map(|q| self.b.reg(state::ymm(num, q), Ty::I64)).collect()
            }
            Arg::Reg(Reg { class: RegClass::Mm, num }) => {
                self.use_mmx();
                vec![self.b.reg(state::mm(num), Ty::I64)]
            }
            Arg::Mem(m) if m.width >= 128 => {
                let at = self.address(m);
                (0..m.width as u64 / 64)
                    .map(|q| {
                        let at = self.plus(at, 8 * q);
                        self.b.load(at, Ty::I64)
                    })
                    .collect()
            }
            _ => {
                let v = self.value(a);
                vec![self.b.zext(v, Ty::I64)]
            }
        }
    }

    /// What any use of an MMX register does to the x87: the top of its stack
    /// becomes 0 and every register holds something.
    fn use_mmx(&mut self) {
        let status = self.b.reg(state::FPU_STATUS, Ty::I16);
        let status = self.b.and(status, Val::Const(!0x3800 & 0xffff, Ty::I16));
        self.b.set(state::FPU_STATUS, status);
        self.b.set(state::FPU_EMPTY, Val::Const(0, Ty::I8));
    }

    /// Write quads to an operand, as many as it holds. A VEX instruction
    /// clears the rest of a vector register; a legacy one leaves it alone.
    fn put(&mut self, a: Arg, quads: &[Val]) {
        match a {
            Arg::Reg(Reg { class: class @ (RegClass::Xmm | RegClass::Ymm), num }) => {
                let held = if class == RegClass::Ymm { 4 } else { 2 };
                for (q, &v) in quads.iter().take(held).enumerate() {
                    self.b.set(state::ymm(num, q as u8), v);
                }
                if self.i.vex {
                    for q in quads.len().min(held)..4 {
                        self.b.set(state::ymm(num, q as u8), k64(0));
                    }
                }
            }
            Arg::Reg(Reg { class: RegClass::Mm, num }) => {
                self.use_mmx();
                self.b.set(state::mm(num), quads[0]);
                self.b.set(state::mm_exponent(num), Val::Const(0xffff, Ty::I16));
            }
            Arg::Reg(r) => {
                let bits = self.bits(a);
                let v = self.b.trunc(quads[0], ty(bits));
                self.write_reg(r, v);
            }
            Arg::Mem(m) => {
                let at = self.address(m);
                if m.width >= 64 {
                    for q in 0..m.width as usize / 64 {
                        let at = self.plus(at, 8 * q as u64);
                        self.b.store(at, quads[q]);
                    }
                } else {
                    let v = self.b.trunc(quads[0], ty(m.width as u8));
                    self.b.store(at, v);
                }
            }
            _ => unreachable!("not a destination"),
        }
    }

    fn immediate(&self) -> u64 {
        self.i
            .args()
            .find_map(|a| match a {
                Arg::Imm(v, _) => Some(v),
                _ => None,
            })
            .expect("an immediate")
    }

    fn operands(&self) -> usize {
        self.i.args().filter(|a| !matches!(a, Arg::Imm(..))).count()
    }

    /// The two source operands: the VEX form names the first one apart from the
    /// destination.
    fn sources(&self) -> (Arg, Arg) {
        if self.i.vex && self.operands() >= 3 {
            (self.i.arg(1), self.i.arg(2))
        } else {
            (self.i.arg(0), self.i.arg(1))
        }
    }

    fn two(&mut self) -> (Vec<Val>, Vec<Val>) {
        let (a, b) = self.sources();
        (self.vector(a), self.vector(b))
    }

    /// How many quads the destination holds.
    fn quads(&self) -> usize {
        match self.i.arg(0) {
            Arg::Reg(Reg { class: RegClass::Ymm, .. }) => 4,
            Arg::Reg(Reg { class: RegClass::Xmm, .. }) => 2,
            _ => 1,
        }
    }

    /// A lane function, in the IR where it can express it.
    fn lane(&mut self, code: Code, a: Val, b: Val, param: u32) -> Val {
        match code {
            Code::And => self.b.and(a, b),
            Code::Or => self.b.or(a, b),
            Code::Xor => self.b.xor(a, b),
            Code::AndNot => {
                let a = self.b.not(a);
                self.b.and(a, b)
            }
            Code::AddQ => self.b.add(a, b),
            Code::SubQ => self.b.sub(a, b),
            _ => self.pure(code, a, b, param),
        }
    }

    /// Replace the low `bits` of `old` with those of `new`.
    fn merge(&mut self, old: Val, new: Val, bits: u8) -> Val {
        if bits == 64 {
            return new;
        }
        let kept = self.b.and(old, k64(!LOW));
        let new = self.b.and(new, k64(LOW));
        self.b.or(kept, new)
    }

    /// Element `n` of a value, zero-extended.
    fn element(&mut self, v: &[Val], bits: u32, n: u32) -> Val {
        let quad = v[(n * bits / 64) as usize];
        let shifted = self.b.bin(BinOp::LShr, quad, k64((n * bits % 64) as u64));
        if bits == 64 {
            shifted
        } else {
            self.b.and(shifted, k64(u64::MAX >> (64 - bits)))
        }
    }

    /// Put elements of `bits` bits together into quads, lowest first.
    fn assemble(&mut self, elements: &[Val], bits: u32) -> Vec<Val> {
        elements
            .chunks(64 / bits as usize)
            .map(|chunk| {
                chunk.iter().enumerate().fold(k64(0), |v, (i, &e)| {
                    let e = self.b.bin(BinOp::Shl, e, k64((i as u32 * bits) as u64));
                    self.b.or(v, e)
                })
            })
            .collect()
    }

    /// `count` quads starting `from` bytes into `v`; past the end is zero.
    fn window(&mut self, v: &[Val], from: usize, count: usize) -> Vec<Val> {
        let quad = |i: usize| v.get(i).copied().unwrap_or(k64(0));
        let shift = (from % 8 * 8) as u64;
        (0..count)
            .map(|j| {
                let at = from / 8 + j;
                if shift == 0 {
                    return quad(at);
                }
                let low = self.b.bin(BinOp::LShr, quad(at), k64(shift));
                let high = self.b.bin(BinOp::Shl, quad(at + 1), k64(64 - shift));
                self.b.or(low, high)
            })
            .collect()
    }

    /// All ones in each element of `bits` bits whose top bit is set.
    fn spread(&mut self, mask: Val, bits: u8) -> Val {
        match bits {
            8 => self.pure(Code::CmpGtB, k64(0), mask, 0),
            32 => self.pure(Code::CmpGtD, k64(0), mask, 0),
            _ => self.b.bin(BinOp::AShr, mask, k64(63)),
        }
    }

    /// `b` where `mask` is set, `a` elsewhere.
    fn choose(&mut self, mask: Val, a: Val, b: Val) -> Val {
        let keep = self.b.not(mask);
        let a = self.b.and(a, keep);
        let b = self.b.and(b, mask);
        self.b.or(a, b)
    }

    pub(super) fn simd(&mut self, shape: Shape) -> Flow {
        let dest = self.i.args().next();
        match shape {
            Shape::ZeroUpper => {
                let registers = if self.long() { 16 } else { 8 };
                let first = if self.i.vl == 256 { 0 } else { 2 };
                for n in 0..registers {
                    for q in first..4 {
                        self.b.set(state::ymm(n, q), k64(0));
                    }
                }
                return Flow::Next;
            }
            Shape::Gather { index, element } => {
                self.gather(index as u32, element as u32);
                return Flow::Next;
            }
            Shape::MaskMove { bits, store } => {
                self.masked_move(bits as u32, store);
                return Flow::Next;
            }
            Shape::Strings { explicit, index } => {
                self.strings(explicit, index);
                return Flow::Next;
            }
            _ => {}
        }
        let dest = dest.expect("a destination");
        let last = self.i.args().filter(|a| !matches!(a, Arg::Imm(..))).last().expect("a source");
        match shape {
            Shape::Bin(code) => {
                let (a, b) = self.two();
                let r: Vec<Val> = (0..a.len()).map(|i| self.lane(code, a[i], b[i], i as u32 & 1)).collect();
                self.put(dest, &r);
            }
            Shape::Un(code) => {
                let s = self.vector(last);
                let r: Vec<Val> = (0..s.len()).map(|i| self.lane(code, s[i], s[i], i as u32 & 1)).collect();
                self.put(dest, &r);
            }
            Shape::Scalar(code, bits) | Shape::ScalarUn(code, bits) => {
                let (mut a, b) = self.two();
                let first = if matches!(shape, Shape::Scalar(..)) { a[0] } else { b[0] };
                let r = self.lane(code, first, b[0], 0);
                a[0] = self.merge(a[0], r, bits);
                self.put(dest, &a);
            }
            Shape::ShiftAll(code) => {
                let (data, count) = match self.i.args().find(|a| matches!(a, Arg::Imm(..))) {
                    Some(Arg::Imm(n, _)) => (self.vector(last), k64(n)),
                    _ => {
                        let (data, count) = self.sources();
                        (self.vector(data), self.vector(count)[0])
                    }
                };
                let r: Vec<Val> = data.into_iter().map(|d| self.pure(code, d, count, 0)).collect();
                self.put(dest, &r);
            }
            Shape::ByteShift { left } => {
                let s = self.vector(last);
                let n = self.immediate().min(16) as usize;
                let mut r = vec![];
                for lane in s.chunks(2) {
                    r.extend(if left {
                        self.window(&[k64(0), k64(0), lane[0], lane[1]], 16 - n, 2)
                    } else {
                        self.window(lane, n, 2)
                    });
                }
                self.put(dest, &r);
            }
            Shape::AlignRight => {
                let (a, b) = self.two();
                let n = self.immediate() as usize;
                let mut r = vec![];
                for (a, b) in a.chunks(2).zip(b.chunks(2)) {
                    let both: Vec<Val> = b.iter().chain(a).copied().collect();
                    r.extend(self.window(&both, n, a.len()));
                }
                self.put(dest, &r);
            }
            Shape::Unpack { bits, high } => {
                let (a, b) = self.two();
                let codes = match bits {
                    8 => Some((Code::UnpackLoB, Code::UnpackHiB)),
                    16 => Some((Code::UnpackLoW, Code::UnpackHiW)),
                    32 => Some((Code::UnpackLoD, Code::UnpackHiD)),
                    _ => None,
                };
                let r = if a.len() == 1 {
                    let (l, h) = codes.expect("MMX has no 64-bit elements to interleave");
                    vec![self.pure(if high { h } else { l }, a[0], b[0], 0)]
                } else {
                    let mut r = vec![];
                    // 128 bits interleave the same half of both operands.
                    for lane in (0..a.len()).step_by(2) {
                        let at = lane + high as usize;
                        let (x, y) = (a[at], b[at]);
                        match codes {
                            Some((l, h)) => r.extend([self.pure(l, x, y, 0), self.pure(h, x, y, 0)]),
                            None => r.extend([x, y]),
                        }
                    }
                    r
                };
                self.put(dest, &r);
            }
            Shape::Pack(code) | Shape::Horizontal(code) => {
                let (a, b) = self.two();
                let r = if a.len() == 1 {
                    vec![self.pure(code, a[0], b[0], 0)]
                } else {
                    let pairs = matches!(code, Code::AddPs | Code::SubPs);
                    let mut r = vec![];
                    for (a, b) in a.chunks(2).zip(b.chunks(2)) {
                        for half in [a, b] {
                            r.push(self.horizontal(code, half[0], half[1], pairs));
                        }
                    }
                    r
                };
                self.put(dest, &r);
            }
            Shape::Move => {
                let v = self.vector(last);
                self.put(dest, &v);
            }
            Shape::MoveZero(bits) => {
                // `movd` with REX.W moves 64 bits.
                let general = self.i.args().find_map(|a| match a {
                    Arg::Reg(Reg { class: RegClass::Gpr(w), .. }) => Some(w),
                    Arg::Mem(m) if m.width == 64 || m.width == 32 => Some(m.width as u8),
                    _ => None,
                });
                let v = self.vector(last)[0];
                let v = self.b.trunc(v, ty(general.unwrap_or(bits)));
                let v = self.b.zext(v, Ty::I64);
                self.put(dest, &[v, k64(0)]);
            }
            Shape::MoveScalar(bits) => {
                if matches!(dest, Arg::Mem(_)) {
                    let v = self.vector(last);
                    self.put(dest, &v);
                } else if matches!(last, Arg::Mem(_)) {
                    let v = self.vector(last)[0];
                    self.put(dest, &[v, k64(0)]);
                } else {
                    let (mut a, b) = self.two();
                    a[0] = self.merge(a[0], b[0], bits);
                    self.put(dest, &a);
                }
            }
            Shape::MoveHalf { from_high, to_high } => {
                if matches!(dest, Arg::Mem(_)) {
                    let v = self.vector(last)[from_high as usize];
                    self.put(dest, &[v]);
                } else {
                    let (mut a, b) = self.two();
                    a[to_high as usize] = b[from_high as usize];
                    self.put(dest, &a);
                }
            }
            Shape::DupLow => {
                let s = self.vector(last);
                let count = self.quads();
                let r: Vec<Val> = (0..count).map(|i| s[i & !1]).collect();
                self.put(dest, &r);
            }
            Shape::DupEven | Shape::DupOdd => {
                let s = self.vector(last);
                let first = (shape == Shape::DupOdd) as u32;
                let mut elements = vec![];
                for i in 0..s.len() as u32 {
                    let e = self.element(&s, 32, 2 * i + first);
                    elements.extend([e, e]);
                }
                let r = self.assemble(&elements, 32);
                self.put(dest, &r);
            }
            Shape::Mask(bits) => {
                let s = self.vector(last);
                let mut mask = k64(0);
                for (i, lane) in s.chunks(2).enumerate() {
                    let high = lane.get(1).copied().unwrap_or(k64(0));
                    let v = self.pure(Code::MoveMask, lane[0], high, bits as u32);
                    let v = self.b.bin(BinOp::Shl, v, k64((i as u32 * 128 / bits as u32) as u64));
                    mask = self.b.or(mask, v);
                }
                self.put(dest, &[mask]);
            }
            Shape::Insert(bits) => {
                let (a, b) = self.two();
                let bits = bits as u32;
                let at = self.immediate() as u32 & (a.len() as u32 * 64 / bits - 1);
                let new = self.b.and(b[0], k64(u64::MAX >> (64 - bits)));
                let mut r = a.clone();
                let quad = (at * bits / 64) as usize;
                let shift = k64((at * bits % 64) as u64);
                let mask = self.b.bin(BinOp::Shl, k64(u64::MAX >> (64 - bits)), shift);
                let new = self.b.bin(BinOp::Shl, new, shift);
                r[quad] = self.choose(mask, a[quad], new);
                self.put(dest, &r);
            }
            Shape::Extract(bits) => {
                let s = self.vector(last);
                let bits = bits as u32;
                let at = self.immediate() as u32 & (s.len() as u32 * 64 / bits - 1);
                let v = self.element(&s, bits, at);
                self.put(dest, &[v]);
            }
            Shape::InsertSingle => {
                let (a, b) = self.two();
                let imm = self.immediate() as u32;
                // From memory there is only one element to take.
                let from = if b.len() == 1 { 0 } else { imm >> 6 };
                let new = self.element(&b, 32, from);
                let mut elements: Vec<Val> = (0..4).map(|i| self.element(&a, 32, i)).collect();
                elements[(imm >> 4 & 3) as usize] = new;
                for (i, e) in elements.iter_mut().enumerate() {
                    if imm >> i & 1 != 0 {
                        *e = k64(0);
                    }
                }
                let r = self.assemble(&elements, 32);
                self.put(dest, &r);
            }
            Shape::Shuffle(bits) => {
                let s = self.vector(last);
                let order = self.immediate() as u32;
                let bits = bits as u32;
                let mut elements = vec![];
                for lane in s.chunks(2) {
                    elements.extend((0..4).map(|i| self.element(lane, bits, order >> (2 * i) & 3)));
                }
                let r = self.assemble(&elements, bits);
                self.put(dest, &r);
            }
            Shape::ShuffleHalf { high } => {
                let s = self.vector(last);
                let order = self.immediate() as u32;
                let base = if high { 4 } else { 0 };
                let mut r = s.clone();
                for (n, lane) in s.chunks(2).enumerate() {
                    let elements: Vec<Val> =
                        (0..4).map(|i| self.element(lane, 16, base + (order >> (2 * i) & 3))).collect();
                    r[2 * n + high as usize] = self.assemble(&elements, 16)[0];
                }
                self.put(dest, &r);
            }
            Shape::ShuffleTwo(bits) => {
                let (a, b) = self.two();
                let order = self.immediate() as u32;
                let mut r = vec![];
                for (n, (a, b)) in a.chunks(2).zip(b.chunks(2)).enumerate() {
                    if bits == 32 {
                        let elements = [
                            self.element(a, 32, order & 3),
                            self.element(a, 32, order >> 2 & 3),
                            self.element(b, 32, order >> 4 & 3),
                            self.element(b, 32, order >> 6 & 3),
                        ];
                        r.extend(self.assemble(&elements, 32));
                    } else {
                        let order = order >> (2 * n);
                        r.extend([a[(order & 1) as usize], b[(order >> 1 & 1) as usize]]);
                    }
                }
                self.put(dest, &r);
            }
            Shape::Comi(code) => {
                let d = self.vector(dest)[0];
                let s = self.vector(last)[0];
                let r = self.pure(code, d, s, 0);
                for (flag, bit) in [(ZF_REG, 0), (PF_REG, 1), (CF_REG, 2)] {
                    let v = self.b.bit(r, bit);
                    self.set_flag(flag, v);
                }
                for flag in [OF_REG, SF_REG, AF_REG] {
                    self.set_flag(flag, Val::i1(false));
                }
            }
            Shape::Compare(code) => {
                let (a, b) = self.two();
                let p = self.immediate() as u32 & if self.i.vex { 31 } else { 7 };
                let r: Vec<Val> = (0..a.len()).map(|i| self.pure(code, a[i], b[i], p)).collect();
                self.put(dest, &r);
            }
            Shape::CompareScalar(code, bits) => {
                let (mut a, b) = self.two();
                let p = self.immediate() as u32 & if self.i.vex { 31 } else { 7 };
                let r = self.pure(code, a[0], b[0], p);
                a[0] = self.merge(a[0], r, bits);
                self.put(dest, &a);
            }
            Shape::Convert(code) => {
                let s = self.vector(last);
                let r: Vec<Val> = s.into_iter().map(|q| self.pure(code, q, k64(0), 0)).collect();
                self.put(dest, &r);
            }
            Shape::Widen(code) => {
                let s = self.vector(last);
                let count = self.quads() as u32;
                let r: Vec<Val> = (0..count)
                    .map(|i| {
                        let e = self.element(&s, 32, i);
                        self.pure(code, e, k64(0), 0)
                    })
                    .collect();
                self.put(dest, &r);
            }
            Shape::Narrow(code) => {
                let s = self.vector(last);
                let elements: Vec<Val> = s
                    .into_iter()
                    .map(|q| {
                        let v = self.pure(code, q, k64(0), 0);
                        self.b.and(v, k64(LOW))
                    })
                    .collect();
                let mut r = self.assemble(&elements, 32);
                r.resize(r.len().max(2), k64(0));
                self.put(dest, &r);
            }
            Shape::ToInt(code, _) => {
                let s = self.vector(last)[0];
                let width = self.bits(dest);
                let v = self.pure(code, s, k64(0), width as u32);
                self.put(dest, &[v]);
            }
            Shape::FromInt(code, bits) => {
                let (from, source) = self.sources();
                let mut a = self.vector(from);
                let width = self.bits(source);
                let s = self.vector(source)[0];
                let r = self.pure(code, s, k64(0), width as u32);
                a[0] = self.merge(a[0], r, bits);
                self.put(dest, &a);
            }
            Shape::MaskedStore => {
                let data = self.vector(dest);
                let mask = self.vector(last);
                let off = self.gpr(7, self.i.addr_size);
                let at = self.linear(self.i.seg.unwrap_or(DS), off);
                for (n, (value, mask)) in data.into_iter().zip(mask).enumerate() {
                    // Bytes not selected are read and written back.
                    let at = self.plus(at, 8 * n as u64);
                    let bytes = self.spread(mask, 8);
                    let old = self.b.load(at, Ty::I64);
                    let v = self.choose(bytes, old, value);
                    self.b.store(at, v);
                }
            }
            Shape::ShuffleBytes => {
                let (a, b) = self.two();
                let r: Vec<Val> = (0..a.len())
                    .map(|i| {
                        // MMX indexes the same eight bytes twice over.
                        let lane = i & !1;
                        let (low, high) = if a.len() == 1 { (a[0], a[0]) } else { (a[lane], a[lane + 1]) };
                        self.pure3(Code::Shufb, low, high, b[i])
                    })
                    .collect();
                self.put(dest, &r);
            }
            Shape::Extend { signed, from, to } => {
                let s = self.vector(last);
                let (from, to) = (from as u32, to as u32);
                let count = self.quads() as u32 * 64 / to;
                let elements: Vec<Val> = (0..count)
                    .map(|i| {
                        let e = self.element(&s, from, i);
                        if !signed {
                            return e;
                        }
                        let up = k64((64 - from) as u64);
                        let e = self.b.bin(BinOp::Shl, e, up);
                        let e = self.b.bin(BinOp::AShr, e, up);
                        if to == 64 {
                            e
                        } else {
                            self.b.and(e, k64(u64::MAX >> (64 - to)))
                        }
                    })
                    .collect();
                let r = self.assemble(&elements, to);
                self.put(dest, &r);
            }
            Shape::Test(mask) => {
                let a = self.vector(dest);
                let b = self.vector(last);
                let (mut both, mut only) = (k64(0), k64(0));
                for (&a, &b) in a.iter().zip(&b) {
                    let x = self.b.and(a, b);
                    both = self.b.or(both, x);
                    let not = self.b.not(a);
                    let x = self.b.and(not, b);
                    only = self.b.or(only, x);
                }
                let both = self.b.and(both, k64(mask));
                let only = self.b.and(only, k64(mask));
                let zf = self.b.is_zero(both);
                let cf = self.b.is_zero(only);
                self.set_flag(ZF_REG, zf);
                self.set_flag(CF_REG, cf);
                for flag in [OF_REG, SF_REG, AF_REG, PF_REG] {
                    self.set_flag(flag, Val::i1(false));
                }
            }
            Shape::Blend(bits) => {
                let (a, b) = self.two();
                let imm = self.immediate();
                let bits = bits as u32;
                let r: Vec<Val> = (0..a.len())
                    .map(|q| {
                        let per = 64 / bits;
                        let mask = (0..per).fold(0u64, |m, e| {
                            let n = q as u32 * per + e;
                            // `pblendw` repeats its eight bits in each lane.
                            let n = if bits == 16 { n % 8 } else { n };
                            if imm >> n & 1 != 0 {
                                m | (u64::MAX >> (64 - bits)) << (e * bits)
                            } else {
                                m
                            }
                        });
                        self.choose(k64(mask), a[q], b[q])
                    })
                    .collect();
                self.put(dest, &r);
            }
            Shape::BlendBy(bits) => {
                let (a, b) = self.two();
                let mask = self.vector(last);
                let r: Vec<Val> = (0..a.len())
                    .map(|q| {
                        let m = self.spread(mask[q], bits);
                        self.choose(m, a[q], b[q])
                    })
                    .collect();
                self.put(dest, &r);
            }
            Shape::Round(code) => {
                let s = self.vector(last);
                let imm = self.immediate() as u32;
                let r: Vec<Val> = s.into_iter().map(|q| self.pure(code, q, q, imm)).collect();
                self.put(dest, &r);
            }
            Shape::RoundScalar(code, bits) => {
                let (mut a, b) = self.two();
                let imm = self.immediate() as u32;
                let r = self.pure(code, b[0], b[0], imm);
                a[0] = self.merge(a[0], r, bits);
                self.put(dest, &a);
            }
            Shape::Dot(bits) => self.dot(bits as u32),
            Shape::SumDifferences => {
                let (a, b) = self.two();
                let imm = self.immediate() as u32;
                let mut r = vec![];
                for (n, (a, b)) in a.chunks(2).zip(b.chunks(2)).enumerate() {
                    let control = imm >> (3 * n);
                    let block = self.element(b, 32, control & 3);
                    for half in 0..2 {
                        let from = (control >> 2 & 1) * 4 + half * 4;
                        r.push(self.pure_full(Code::SadBlock, a[0], a[1], block, from));
                    }
                }
                self.put(dest, &r);
            }
            Shape::MinPosition => {
                let s = self.vector(last);
                let v = self.pure(Code::MinPosWord, s[0], s[1], 0);
                self.put(dest, &[v, k64(0)]);
            }
            Shape::Aes(code) => {
                let (a, b) = self.two();
                let r = [
                    self.pure_full(code, a[0], a[1], b[0], 0),
                    self.pure_full(code, a[0], a[1], b[1], 1),
                ];
                self.put(dest, &r);
            }
            Shape::AesInverseMix => {
                let s = self.vector(last);
                let r = [self.pure(Code::AesImc, s[0], s[1], 0), self.pure(Code::AesImc, s[0], s[1], 1)];
                self.put(dest, &r);
            }
            Shape::AesKeyAssist => {
                let s = self.vector(last);
                let constant = self.immediate() as u32 & 0xff;
                let r = [
                    self.pure(Code::AesKeygen, s[0], s[1], constant),
                    self.pure(Code::AesKeygen, s[0], s[1], constant | 0x100),
                ];
                self.put(dest, &r);
            }
            Shape::CarrylessMultiply => {
                let (a, b) = self.two();
                let imm = self.immediate();
                let (x, y) = (a[(imm & 1) as usize], b[(imm >> 4 & 1) as usize]);
                let r = [self.pure(Code::ClMul, x, y, 0), self.pure(Code::ClMul, x, y, 1)];
                self.put(dest, &r);
            }
            Shape::Broadcast(bits) => {
                let s = self.vector(last);
                let count = self.quads();
                let r: Vec<Val> = if bits == 128 {
                    (0..count).map(|q| s[q & 1]).collect()
                } else {
                    let e = self.element(&s, bits as u32, 0);
                    let quad = self.assemble(&vec![e; 64 / bits as usize], bits as u32)[0];
                    vec![quad; count]
                };
                self.put(dest, &r);
            }
            Shape::Permute2 => {
                let (a, b) = self.two();
                let imm = self.immediate();
                let mut r = vec![];
                for half in 0..2 {
                    let control = imm >> (4 * half);
                    let from = if control & 2 == 0 { &a } else { &b };
                    let at = 2 * (control & 1) as usize;
                    r.extend(if control & 8 != 0 { [k64(0); 2] } else { [from[at], from[at + 1]] });
                }
                self.put(dest, &r);
            }
            Shape::InsertLane => {
                let (mut a, b) = self.two();
                let at = 2 * (self.immediate() & 1) as usize;
                a[at..at + 2].copy_from_slice(&b[..2]);
                self.put(dest, &a);
            }
            Shape::ExtractLane => {
                let s = self.vector(last);
                let at = 2 * (self.immediate() & 1) as usize;
                self.put(dest, &s[at..at + 2]);
            }
            Shape::PermuteQuads => {
                let s = self.vector(last);
                let order = self.immediate() as usize;
                let r: Vec<Val> = (0..4).map(|i| s[order >> (2 * i) & 3]).collect();
                self.put(dest, &r);
            }
            Shape::PermuteDoubles => {
                let (order, table) = self.two();
                let elements: Vec<Val> = (0..8)
                    .map(|i| {
                        let pick = self.element(&order, 32, i);
                        let (one, two, four) = (self.b.bit(pick, 0), self.b.bit(pick, 1), self.b.bit(pick, 2));
                        let low = self.b.select(two, table[1], table[0]);
                        let high = self.b.select(two, table[3], table[2]);
                        let quad = self.b.select(four, high, low);
                        let shift = self.b.select(one, k64(32), k64(0));
                        let v = self.b.bin(BinOp::LShr, quad, shift);
                        self.b.and(v, k64(LOW))
                    })
                    .collect();
                let r = self.assemble(&elements, 32);
                self.put(dest, &r);
            }
            Shape::PermuteImmediate(bits) => {
                let s = self.vector(last);
                let order = self.immediate() as u32;
                let r = if bits == 32 {
                    let mut elements = vec![];
                    for lane in s.chunks(2) {
                        elements.extend((0..4).map(|i| self.element(lane, 32, order >> (2 * i) & 3)));
                    }
                    self.assemble(&elements, 32)
                } else {
                    (0..s.len()).map(|i| s[(i & !1) + (order >> i & 1) as usize]).collect()
                };
                self.put(dest, &r);
            }
            Shape::PermuteVariable(code) => {
                let (a, b) = self.two();
                let r: Vec<Val> = (0..a.len())
                    .map(|i| self.pure3(code, a[i & !1], a[(i & !1) + 1], b[i]))
                    .collect();
                self.put(dest, &r);
            }
            Shape::Fma { code, order, negate, scalar } => {
                let mut first = self.vector(dest);
                let second = self.vector(self.i.arg(1));
                let third = self.vector(self.i.arg(2));
                // The order names which operands multiply and which is added.
                let (x, y, z) = match order {
                    132 => (&first, &third, &second),
                    213 => (&second, &first, &third),
                    _ => (&second, &third, &first),
                };
                let param = |q: usize| negate as u32 | (q as u32 & 1) << 3;
                if scalar {
                    let (x, y, z) = (x[0], y[0], z[0]);
                    let r = self.pure_full(code, x, y, z, param(0));
                    first[0] = self.merge(first[0], r, if code == Code::FmaSs { 32 } else { 64 });
                    self.put(dest, &first);
                } else {
                    let r: Vec<Val> =
                        (0..first.len()).map(|q| self.pure_full(code, x[q], y[q], z[q], param(q))).collect();
                    self.put(dest, &r);
                }
            }
            Shape::HalfToSingle => {
                let s = self.vector(last);
                let r: Vec<Val> = (0..self.quads() as u32)
                    .map(|i| {
                        let halves = self.element(&s, 32, i);
                        self.pure(Code::HalfToSingle, halves, k64(0), 0)
                    })
                    .collect();
                self.put(dest, &r);
            }
            Shape::SingleToHalf => {
                let s = self.vector(last);
                let imm = self.immediate() as u32;
                let elements: Vec<Val> =
                    s.into_iter().map(|q| self.pure(Code::SingleToHalf, q, k64(0), imm)).collect();
                let mut r = self.assemble(&elements, 32);
                r.resize(r.len().max(2), k64(0));
                self.put(dest, &r);
            }
            Shape::Strings { .. } | Shape::Gather { .. } | Shape::MaskMove { .. } | Shape::ZeroUpper => {
                unreachable!("handled above")
            }
        }
        Flow::Next
    }

    /// `[a0 op a1, b0 op b1]` for one half of the result, from the halves of one
    /// operand.
    fn horizontal(&mut self, code: Code, low: Val, high: Val, pairs: bool) -> Val {
        if !pairs {
            return self.pure(code, low, high, 0);
        }
        let v = [low, high];
        let (a, b) = (self.element(&v, 32, 0), self.element(&v, 32, 2));
        let (c, d) = (self.element(&v, 32, 1), self.element(&v, 32, 3));
        let firsts = self.assemble(&[a, b], 32)[0];
        let seconds = self.assemble(&[c, d], 32)[0];
        self.pure(code, firsts, seconds, 0)
    }

    /// `dpps` and `dppd`: multiply the elements the immediate selects, add them
    /// up, and store the sum where it says.
    fn dot(&mut self, bits: u32) {
        let (a, b) = self.two();
        let imm = self.immediate() as u32;
        let (mul, add) = if bits == 32 { (Code::MulSs, Code::AddSs) } else { (Code::MulSd, Code::AddSd) };
        let count = 128 / bits;
        let low = u64::MAX >> (64 - bits);
        let mut r = vec![];
        for (a, b) in a.chunks(2).zip(b.chunks(2)) {
            let products: Vec<Val> = (0..count)
                .map(|i| {
                    if imm >> (4 + i) & 1 == 0 {
                        return k64(0);
                    }
                    let (x, y) = (self.element(a, bits, i), self.element(b, bits, i));
                    let v = self.pure(mul, x, y, 0);
                    self.b.and(v, k64(low))
                })
                .collect();
            // Each element of the result adds in its own order, which shows
            // in which NaN comes out.
            let mut sum = |x: Val, y: Val| {
                let v = self.pure(add, x, y, 0);
                self.b.and(v, k64(low))
            };
            let sums: Vec<Val> = if count == 2 {
                vec![sum(products[0], products[1]); 2]
            } else {
                let pairs: Vec<Val> = (0..4).map(|i| sum(products[i ^ 1], products[i])).collect();
                (0..4).map(|i| sum(pairs[i], pairs[i ^ 2])).collect()
            };
            let elements: Vec<Val> =
                (0..count as usize).map(|i| if imm >> i & 1 != 0 { sums[i] } else { k64(0) }).collect();
            r.extend(self.assemble(&elements, bits));
        }
        let dest = self.i.arg(0);
        self.put(dest, &r);
    }

    fn strings(&mut self, explicit: bool, index: bool) {
        let a = self.vector(self.i.arg(0));
        let b = self.vector(self.i.arg(1));
        for (n, v) in a.into_iter().chain(b).enumerate() {
            self.state(Operation::StringOperand, n as u32, v, k64(0));
        }
        let wide = self.i.width == 64;
        let (first, second) = if explicit {
            let bits = if wide { 64 } else { 32 };
            (self.gpr(0, bits), self.gpr(2, bits))
        } else {
            (k64(0), k64(0))
        };
        let control = self.immediate() as u32 | (explicit as u32) << 8 | (wide as u32) << 9;
        let r = self.state(Operation::StringCompare, control, first, second);
        for (flag, bit) in [(CF_REG, 32), (ZF_REG, 33), (SF_REG, 34), (OF_REG, 35)] {
            let v = self.b.bit(r, bit);
            self.set_flag(flag, v);
        }
        for flag in [AF_REG, PF_REG] {
            self.set_flag(flag, Val::i1(false));
        }
        if index {
            let v = self.b.trunc(r, Ty::I32);
            self.set_gpr(1, v);
        } else {
            let mask = [
                self.state(Operation::StringMask, 0, k64(0), k64(0)),
                self.state(Operation::StringMask, 1, k64(0), k64(0)),
            ];
            self.put(Arg::Reg(Reg { class: RegClass::Xmm, num: 0 }), &mask);
        }
    }

    /// An address that is safe to access when `enabled` is not set, so that
    /// elements masked off cannot fault.
    fn guarded(&mut self, enabled: Val, address: Val) -> Val {
        let sp = self.sp();
        let spare = self.stack_address(sp);
        self.b.select(enabled, address, spare)
    }

    fn masked_move(&mut self, bits: u32, store: bool) {
        let (memory, mask, data) = if store {
            (self.i.arg(0), self.i.arg(1), self.i.arg(2))
        } else {
            (self.i.arg(2), self.i.arg(1), self.i.arg(0))
        };
        let Arg::Mem(m) = memory else { unreachable!("a memory operand") };
        let mask = self.vector(mask);
        let at = self.address(m);
        let values = if store { self.vector(data) } else { vec![] };
        let mut loaded = vec![];
        for i in 0..mask.len() as u32 * 64 / bits {
            let top = self.element(&mask, bits, i);
            let enabled = self.b.bit(top, bits - 1);
            let element = self.plus(at, (i * bits / 8) as u64);
            let element = self.guarded(enabled, element);
            let old = self.b.load(element, ty(bits as u8));
            if store {
                let new = self.element(&values, bits, i);
                let new = self.b.trunc(new, ty(bits as u8));
                let v = self.b.select(enabled, new, old);
                self.b.store(element, v);
            } else {
                let v = self.b.select(enabled, old, k(0, ty(bits as u8)));
                loaded.push(self.b.zext(v, Ty::I64));
            }
        }
        if !store {
            let r = self.assemble(&loaded, bits);
            self.put(data, &r);
        }
    }

    fn gather(&mut self, index_bits: u32, element_bits: u32) {
        let (dest, mask_arg) = (self.i.arg(0), self.i.arg(2));
        let Arg::Mem(m) = self.i.arg(1) else { unreachable!("a memory operand") };
        let index = m.index.expect("a vector index");
        let index: Vec<Val> =
            (0..(m.vector / 64) as u8).map(|q| self.b.reg(state::ymm(index, q), Ty::I64)).collect();
        let old = self.vector(dest);
        let mask = self.vector(mask_arg);
        let count = (old.len() as u32 * 64 / element_bits).min(index.len() as u32 * 64 / index_bits);
        let address = ty(self.i.addr_size);
        let mut elements = vec![];
        for i in 0..count {
            let top = self.element(&mask, element_bits, i);
            let enabled = self.b.bit(top, element_bits - 1);
            let offset = self.element(&index, index_bits, i);
            let offset = if index_bits == 32 {
                let low = self.b.trunc(offset, Ty::I32);
                self.b.sext(low, Ty::I64)
            } else {
                offset
            };
            let offset = self.b.bin(BinOp::Shl, offset, k64(m.scale.trailing_zeros() as u64));
            let mut offset = self.b.add(offset, k64(m.disp as u64));
            if let Some(base) = m.base {
                let base = self.gpr(base, self.i.addr_size);
                let base = self.b.zext(base, Ty::I64);
                offset = self.b.add(base, offset);
            }
            let offset = self.b.trunc(offset, address);
            let at = self.linear(m.seg, offset);
            let at = self.guarded(enabled, at);
            let v = self.b.load(at, ty(element_bits as u8));
            let v = self.b.zext(v, Ty::I64);
            let kept = self.element(&old, element_bits, i);
            elements.push(self.b.select(enabled, v, kept));
        }
        let mut r = self.assemble(&elements, element_bits);
        r.resize(old.len(), k64(0));
        self.put(dest, &r);
        let zero = vec![k64(0); mask.len()];
        self.put(mask_arg, &zero);
    }
}
