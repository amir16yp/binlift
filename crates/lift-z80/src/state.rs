//! CPU state shared between generated code and the runtime.

use lift_core::{RegDesc, RegId, StateLayout, Ty};
use std::mem::offset_of;

macro_rules! state {
    ($($id:ident $field:ident : $rust:ty = $ty:ident,)*) => {
        /// Generated code addresses these fields by offset; see [`REGISTERS`].
        #[repr(C)]
        #[derive(Clone, Debug, Default)]
        pub struct State {
            $(pub $field: $rust,)*
            pub budget: i32,
            pub depth: u32,
        }

        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        enum Number { $($id,)* }
        $(pub const $id: RegId = RegId(Number::$id as u16);)*

        pub static REGISTERS: &[RegDesc] = &[
            $(RegDesc { name: stringify!($field), ty: Ty::$ty, offset: offset_of!(State, $field) as u32 },)*
        ];

        impl State {
            pub fn reg(&self, r: RegId) -> u64 {
                match r {
                    $($id => self.$field as u64,)*
                    _ => unreachable!("no register {}", r.0),
                }
            }
            pub fn set_reg(&mut self, r: RegId, v: u64) {
                match r {
                    $($id => self.$field = v as $rust,)*
                    _ => unreachable!("no register {}", r.0),
                }
            }
        }
    };
}

state! {
    A a: u8 = I8,
    B b: u8 = I8,
    C c: u8 = I8,
    D d: u8 = I8,
    E e: u8 = I8,
    H h: u8 = I8,
    L l: u8 = I8,
    IXH ixh: u8 = I8,
    IXL ixl: u8 = I8,
    IYH iyh: u8 = I8,
    IYL iyl: u8 = I8,
    SF sf: u8 = I1,
    ZF zf: u8 = I1,
    HF hf: u8 = I1,
    PF pf: u8 = I1,
    NF nf: u8 = I1,
    CF cf: u8 = I1,
    // Bits 3 and 5 of this are those of the flag register.
    XY xy: u8 = I8,
    // The second register set.
    A2 a2: u8 = I8,
    F2 f2: u8 = I8,
    B2 b2: u8 = I8,
    C2 c2: u8 = I8,
    D2 d2: u8 = I8,
    E2 e2: u8 = I8,
    H2 h2: u8 = I8,
    L2 l2: u8 = I8,
    I i: u8 = I8,
    // Not flags to the analyses (`I1`), because the runtime reads them at times
    // they do not know about.
    IFF1 iff1: u8 = I8,
    IFF2 iff2: u8 = I8,
    IM im: u8 = I8,
    SP sp: u16 = I16,
    // Address of the next instruction, with the bank above bit 15.
    PC pc: u32 = I32,
}

impl State {
    /// The flag register, as `PUSH AF` stores it.
    pub fn f(&self) -> u8 {
        self.sf << 7 | self.zf << 6 | self.hf << 4 | self.pf << 2 | self.nf << 1 | self.cf | self.xy & 0x28
    }
}

pub const LAYOUT: StateLayout = StateLayout {
    pc: PC,
    mode: None,
    mode_shift: 0,
    budget_offset: offset_of!(State, budget) as u32,
    depth_offset: offset_of!(State, depth) as u32,
    tick_every_block: true,
};
