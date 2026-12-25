//! Instructions for operating systems, and the state they manage.

use super::*;

impl Ctx<'_> {
    pub(super) fn system(&mut self) -> Flow {
        use Op::*;
        match self.i.op {
            // Nothing to do on one processor without caches or paging.
            Nop | Pause | Wait | Prefetch | Fence | Clflush | Monitor | Mwait | Invd | Wbinvd | Invlpg => {}
            Emms => {
                self.state(Operation::Emms, 0, k64(0), k64(0));
            }
            Clts => {
                let cr0 = self.state(Operation::ReadControl, 0, k64(0), k64(0));
                let cr0 = self.b.and(cr0, k64(!8));
                self.state(Operation::WriteControl, 0, cr0, k64(0));
            }
            MovCr | MovDr | MovTr => return self.move_control(),
            Smsw => {
                let v = self.state(Operation::ReadControl, 0, k64(0), k64(0));
                let a = self.i.arg(0);
                let bits = if matches!(a, Arg::Mem(_)) { 16 } else { self.i.width };
                let v = self.b.trunc(v, ty(bits));
                let p = self.place(a);
                self.store(p, v);
            }
            Lmsw => {
                let v = self.value(self.i.arg(0));
                let v = self.b.zext(v, Ty::I64);
                let cr0 = self.state(Operation::ReadControl, 0, k64(0), k64(0));
                // PE can be set this way but not cleared.
                let low = self.b.and(v, k64(0xf));
                let pe = self.b.and(cr0, k64(1));
                let low = self.b.or(low, pe);
                let high = self.b.and(cr0, k64(!0xf));
                let new = self.b.or(high, low);
                self.state(Operation::WriteControl, 0, new, k64(0));
                return self.after_protection_change(new);
            }
            Sgdt | Sidt => {
                let Arg::Mem(m) = self.i.arg(0) else { unreachable!("SGDT takes memory") };
                let at = self.address(m);
                let table = if self.i.op == Sgdt { 0 } else { 2 };
                let limit = self.state(Operation::ReadTable, table, k64(0), k64(0));
                let limit = self.b.trunc(limit, Ty::I16);
                let base = self.state(Operation::ReadTable, table + 1, k64(0), k64(0));
                self.b.store(at, limit);
                let above = self.plus(at, 2);
                let base = if self.long() { base } else { self.b.trunc(base, Ty::I32) };
                self.b.store(above, base);
            }
            Lgdt | Lidt => {
                let Arg::Mem(m) = self.i.arg(0) else { unreachable!("LGDT takes memory") };
                let at = self.address(m);
                let limit = self.b.load(at, Ty::I16);
                let above = self.plus(at, 2);
                let mut base = self.b.load(above, if self.long() { Ty::I64 } else { Ty::I32 });
                if self.i.width == 16 && !self.long() {
                    base = self.b.and(base, k(0xff_ffff, Ty::I32));
                }
                let table = (self.i.op == Lidt) as u32;
                self.state(Operation::WriteTable, table, base, limit);
            }
            Sldt | Str => {
                let which = if self.i.op == Sldt { 4 } else { 5 };
                let v = self.state(Operation::ReadTable, which, k64(0), k64(0));
                let a = self.i.arg(0);
                let bits = if matches!(a, Arg::Mem(_)) { 16 } else { self.i.width };
                let v = self.b.trunc(v, ty(bits));
                let p = self.place(a);
                self.store(p, v);
            }
            Lldt | Ltr => {
                let selector = self.value(self.i.arg(0));
                let descriptor = self.descriptor(selector);
                let op = if self.i.op == Lldt { Operation::LoadLdt } else { Operation::LoadTask };
                self.state(op, 0, selector, descriptor);
            }
            Lar | Lsl | Verr | Verw => {
                let kind = match self.i.op {
                    Lar => 0,
                    Lsl => 1,
                    Verr => 2,
                    _ => 3,
                };
                let source = self.i.arg(if kind < 2 { 1 } else { 0 });
                let selector = self.value(source);
                let selector = self.b.trunc(selector, Ty::I16);
                let descriptor = self.descriptor(selector);
                let result = self.state(Operation::Query, kind, selector, descriptor);
                let ok = self.b.bit(result, 63);
                self.set_flag(ZF_REG, ok);
                if kind < 2 {
                    let dest = self.i.arg(0);
                    let w = self.i.width;
                    let new = self.b.trunc(result, ty(w));
                    let p = self.place(dest);
                    let old = self.load(p, w);
                    let v = self.b.select(ok, new, old);
                    self.store(p, v);
                }
            }
            Cpuid => {
                let (leaf, sub) = (self.gpr(0, 32), self.gpr(1, 32));
                // EAX, EBX, ECX, EDX.
                let out: Vec<Val> = (0..4)
                    .map(|n| self.state(Operation::Cpuid, n | (self.level as u32) << 2, leaf, sub))
                    .collect();
                for (register, v) in [0, 3, 1, 2].into_iter().zip(out) {
                    self.b.set(state::gpr(register), v);
                }
            }
            Rdtsc => {
                let v = self.state(Operation::Tsc, 0, k64(0), k64(0));
                self.split_into_edx_eax(v);
            }
            Rdpmc => self.split_into_edx_eax(k64(0)),
            Rdmsr => {
                let n = self.gpr(1, 32);
                let v = self.state(Operation::ReadMsr, 0, n, k64(0));
                self.split_into_edx_eax(v);
            }
            Wrmsr => {
                let n = self.gpr(1, 32);
                let (low, high) = (self.gpr(0, 32), self.gpr(2, 32));
                let (low, high) = (self.b.zext(low, Ty::I64), self.b.zext(high, Ty::I64));
                let high = self.b.bin(BinOp::Shl, high, k64(32));
                let v = self.b.or(high, low);
                self.state(Operation::WriteMsr, 0, n, v);
            }
            Swapgs => {
                self.state(Operation::SwapGs, 0, k64(0), k64(0));
            }
            Ldmxcsr => {
                let v = self.value(self.i.arg(0));
                let v = self.b.and(v, Val::i32(0xffff));
                self.b.set(MXCSR, v);
            }
            Stmxcsr => {
                let v = self.b.reg(MXCSR, Ty::I32);
                let p = self.place(self.i.arg(0));
                self.store(p, v);
            }
            Fxsave | Fxrstor => {
                let Arg::Mem(m) = self.i.arg(0) else { unreachable!("FXSAVE takes memory") };
                let at = self.address(m);
                let registers = if self.long() { 16 } else { 8 };
                for n in 0..20 + 2 * registers {
                    let at = self.plus(at, 8 * n as u64);
                    let long = k64(self.long() as u64);
                    if self.i.op == Fxsave {
                        let v = self.state(Operation::Fxsave, n, long, k64(0));
                        self.b.store(at, v);
                    } else {
                        let v = self.b.load(at, Ty::I64);
                        self.state(Operation::Fxrstor, n, v, long);
                    }
                }
            }
            other => unreachable!("{other:?} has no semantics"),
        }
        Flow::Next
    }

    pub(super) fn split_into_edx_eax(&mut self, v: Val) {
        let low = self.b.trunc(v, Ty::I32);
        let high = self.b.bin(BinOp::LShr, v, k64(32));
        let high = self.b.trunc(high, Ty::I32);
        self.set_gpr(0, low);
        self.set_gpr(2, high);
    }

    /// MOV to and from control, debug and test registers.
    fn move_control(&mut self) -> Flow {
        let (to, from) = (self.i.arg(0), self.i.arg(1));
        let (read, write) = match self.i.op {
            Op::MovCr => (Operation::ReadControl, Operation::WriteControl),
            Op::MovDr => (Operation::ReadDebug, Operation::WriteDebug),
            _ => (Operation::ReadTest, Operation::WriteTest),
        };
        let special = |a: Arg| match a {
            Arg::Reg(r) if matches!(r.class, RegClass::Cr | RegClass::Dr | RegClass::Tr) => Some(r.num as u32),
            _ => None,
        };
        if let Some(n) = special(to) {
            let v = self.value(from);
            let v = self.b.zext(v, Ty::I64);
            self.state(write, n, v, k64(0));
            if self.i.op == Op::MovCr && n == 0 {
                return self.after_protection_change(v);
            }
        } else if let Some(n) = special(from) {
            let v = self.state(read, n, k64(0), k64(0));
            let Arg::Reg(r) = to else { unreachable!("the destination is a register") };
            let v = if r.class == RegClass::Gpr(64) { v } else { self.b.trunc(v, Ty::I32) };
            self.write_reg(r, v);
        }
        Flow::Next
    }

    /// 16-bit code stays 16-bit when PE changes, but segment loads that follow
    /// mean something else.
    fn after_protection_change(&mut self, cr0: Val) -> Flow {
        if !matches!(self.i.mode, MODE_16 | MODE_REAL) {
            return Flow::Next;
        }
        let protected = self.b.trunc(cr0, Ty::I1);
        let mode = self.b.select(protected, k(MODE_16 as u64, Ty::I8), k(MODE_REAL as u64, Ty::I8));
        let next = self.after();
        Flow::Indirect { target: k64(next.addr), mode, known: vec![next] }
    }
}
