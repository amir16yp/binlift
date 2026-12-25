//! Operations that recur across instruction sets.
//!
//! Lifters should build on these instead of restating them, so that (say) an
//! overflow flag has a single definition however many ISAs compute one.

use crate::builder::Builder;
use crate::ir::*;

/// Condition flags of an addition or subtraction.
#[derive(Clone, Copy, Debug)]
pub struct Flags {
    pub negative: Val,
    pub zero: Val,
    /// Carry out of the top bit. For subtraction this is the raw adder carry,
    /// i.e. set when there was *no* borrow; x86-style ISAs invert it.
    pub carry: Val,
    /// Signed overflow.
    pub overflow: Val,
}

impl Builder {
    pub fn is_negative(&mut self, v: Val) -> Val {
        self.cmp(CmpOp::Slt, v, Val::Const(0, v.ty()))
    }
    pub fn is_zero(&mut self, v: Val) -> Val {
        self.cmp(CmpOp::Eq, v, Val::Const(0, v.ty()))
    }

    /// `a + b + carry_in`.
    pub fn add_with_carry(&mut self, a: Val, b: Val, carry_in: Val) -> (Val, Flags) {
        let ty = a.ty();
        let cin = self.zext(carry_in, ty);
        let sum = self.add(a, b);
        let r = self.add(sum, cin);

        let carry = if ty == Ty::I64 {
            // No wider type: there is a carry if both top bits are set, or
            // either is and the sum's is not.
            let (both, any, clear) = (self.and(a, b), self.or(a, b), self.not(r));
            let lost = self.and(any, clear);
            let c = self.or(both, lost);
            self.is_negative(c)
        } else {
            let (wa, wb) = (self.zext(a, Ty::I64), self.zext(b, Ty::I64));
            let wc = self.zext(carry_in, Ty::I64);
            let wide = self.add(wa, wb);
            let wide = self.add(wide, wc);
            self.bit(wide, ty.bits())
        };

        // Overflow: the operands agree in sign and the result does not.
        let (x, y) = (self.xor(a, r), self.xor(b, r));
        let o = self.and(x, y);
        let overflow = self.is_negative(o);
        (r, Flags { negative: self.is_negative(r), zero: self.is_zero(r), carry, overflow })
    }

    /// `a - b`.
    pub fn sub_with_flags(&mut self, a: Val, b: Val) -> (Val, Flags) {
        let r = self.sub(a, b);
        let carry = self.cmp(CmpOp::Ule, b, a);
        let (x, y) = (self.xor(a, b), self.xor(a, r));
        let o = self.and(x, y);
        let overflow = self.is_negative(o);
        (r, Flags { negative: self.is_negative(r), zero: self.is_zero(r), carry, overflow })
    }

    /// Rotate a 32-bit value right. `amount` must be below 32.
    pub fn rotate_right32(&mut self, v: Val, amount: Val) -> Val {
        if amount.as_const() == Some(0) {
            return v;
        }
        let wide = self.zext(v, Ty::I64);
        let high = self.bin(BinOp::Shl, wide, Val::Const(32, Ty::I64));
        let both = self.or(wide, high);
        let amount = self.zext(amount, Ty::I64);
        let r = self.bin(BinOp::LShr, both, amount);
        self.trunc(r, Ty::I32)
    }
}
