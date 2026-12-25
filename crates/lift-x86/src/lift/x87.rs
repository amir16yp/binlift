//! x87: move memory operands to and from the helpers.

use super::*;
use crate::x87::{memory_form, Access};

/// `FNSTSW AX`.
const STATUS_TO_AX: u16 = 0xdfe0;
/// `FNINIT`.
const INITIALIZE: u16 = 0xdbe3;

impl Ctx<'_> {
    fn fpu(&mut self, opcode: u16, a: Val, b: Val) -> Val {
        self.state(Operation::Fpu, opcode as u32, a, b)
    }

    pub(super) fn x87(&mut self) -> Flow {
        let opcode = self.i.opcode;
        let Some(Arg::Mem(m)) = self.i.args().next() else {
            let v = self.fpu(opcode, k64(0), k64(0));
            if opcode == STATUS_TO_AX {
                let v = self.b.trunc(v, Ty::I16);
                self.set_gpr(0, v);
            }
            return Flow::Next;
        };
        let at = self.address(m);
        let (_, access, _) = memory_form(opcode).expect("checked by the decoder");
        // The environment is seven words or doublewords.
        let word: u64 = if self.i.width == 16 { 2 } else { 4 };
        match access {
            Access::Load(80) => {
                let low = self.b.load(at, Ty::I64);
                let above = self.plus(at, 8);
                let high = self.b.load(above, Ty::I16);
                self.fpu(opcode, low, high);
            }
            Access::Load(w) => {
                let v = self.b.load(at, ty(w));
                self.fpu(opcode, v, k64(0));
            }
            Access::Store(80) => {
                let low = self.fpu(opcode, k64(0), k64(0));
                self.b.store(at, low);
                let high = self.state(Operation::FpuHigh, opcode as u32, k64(0), k64(0));
                let high = self.b.trunc(high, Ty::I16);
                let above = self.plus(at, 8);
                self.b.store(above, high);
            }
            Access::Store(w) => {
                let v = self.fpu(opcode, k64(0), k64(0));
                let v = self.b.trunc(v, ty(w));
                self.b.store(at, v);
            }
            Access::StoreEnvironment => {
                self.store_environment(at, word);
                self.state(Operation::EnvironmentStored, 0, k64(0), k64(0));
            }
            Access::LoadEnvironment => self.load_environment(at, word),
            Access::Save => {
                self.store_environment(at, word);
                for i in 0..8 {
                    let low = self.state(Operation::FpuRead, i, k64(0), k64(0));
                    let high = self.state(Operation::FpuRead, i + 8, k64(0), k64(0));
                    let high = self.b.trunc(high, Ty::I16);
                    let slot = self.plus(at, 7 * word + 10 * i as u64);
                    self.b.store(slot, low);
                    let above = self.plus(slot, 8);
                    self.b.store(above, high);
                }
                self.fpu(INITIALIZE, k64(0), k64(0));
            }
            Access::Restore => {
                self.load_environment(at, word);
                for i in 0..8 {
                    let slot = self.plus(at, 7 * word + 10 * i as u64);
                    let low = self.b.load(slot, Ty::I64);
                    let above = self.plus(slot, 8);
                    let high = self.b.load(above, Ty::I16);
                    self.state(Operation::FpuWrite, i, low, high);
                }
            }
        }
        Flow::Next
    }

    fn store_environment(&mut self, at: Val, word: u64) {
        for i in 0..7 {
            let v = self.state(Operation::EnvironmentRead, i, k64(word), k64(0));
            let v = self.b.trunc(v, ty(8 * word as u8));
            let slot = self.plus(at, word * i as u64);
            self.b.store(slot, v);
        }
    }

    fn load_environment(&mut self, at: Val, word: u64) {
        for i in 0..3 {
            let slot = self.plus(at, word * i as u64);
            let v = self.b.load(slot, Ty::I16);
            self.state(Operation::EnvironmentWrite, i, v, k64(0));
        }
    }
}
