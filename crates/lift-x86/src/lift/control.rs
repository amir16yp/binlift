//! Transfers of control, and the stack.

use super::*;
use crate::helpers::{HALT, INT, SYSCALL, UNDEFINED, VIRTUALIZATION};

impl Ctx<'_> {
    pub(super) fn control(&mut self) -> Flow {
        use Op::*;
        match self.i.op {
            Jcc => {
                let taken = self.condition(self.i.cc);
                self.when(taken);
                return self.jump_relative();
            }
            Loop | Loope | Loopne => {
                let a = ty(self.i.addr_size);
                let count = self.gpr(1, self.i.addr_size);
                let count = self.b.sub(count, k(1, a));
                self.set_gpr(1, count);
                let mut again = self.b.cmp(CmpOp::Ne, count, k(0, a));
                if self.i.op != Loop {
                    let mut zf = self.flag(ZF_REG);
                    if self.i.op == Loopne {
                        zf = self.b.not(zf);
                    }
                    again = self.b.and(again, zf);
                }
                self.when(again);
                return self.jump_relative();
            }
            Jcxz => {
                let count = self.gpr(1, self.i.addr_size);
                let none = self.b.is_zero(count);
                self.when(none);
                return self.jump_relative();
            }
            Jmp => match self.i.arg(0) {
                Arg::Rel(_) => return self.jump_relative(),
                a => {
                    let off = self.value(a);
                    let target = self.in_code_segment(off);
                    return self.indirect(target);
                }
            },
            Call => {
                // The target is read before the return address is pushed.
                let target = match self.i.arg(0) {
                    Arg::Rel(t) => Err(CodeAddr::new(t, self.i.mode)),
                    a => {
                        let off = self.value(a);
                        Ok(self.in_code_segment(off))
                    }
                };
                let ret = self.return_offset(self.i.width);
                self.push(ret);
                return match target {
                    Err(target) => Flow::Call { target, ret: self.after() },
                    Ok(target) => {
                        let mode = k(self.i.mode as u64, Ty::I8);
                        Flow::IndirectCall { target, mode, ret: self.after() }
                    }
                };
            }
            Ret => {
                let off = self.pop(self.i.width);
                self.release();
                let target = self.in_code_segment(off);
                return self.indirect(target);
            }
            JmpFar | CallFar => return self.far_transfer(),
            RetFar => {
                let off = self.pop(self.i.width);
                let selector = self.pop(self.i.width);
                let selector = self.b.trunc(selector, Ty::I16);
                self.release();
                return self.enter_segment(selector, off);
            }
            Iret => return self.interrupt_return(),
            Push => {
                let a = self.i.arg(0);
                let mut v = self.value(a);
                let width = ty(self.i.width);
                // A selector occupies the low half of its slot.
                v = self.b.zext(v, width);
                // The 8086 pushes SP as it is after the decrement.
                if self.level < Level::I286 && matches!(a, Arg::Reg(Reg { class: RegClass::Gpr(16), num: 4 })) {
                    v = self.b.sub(v, k(2, width));
                }
                self.push(v);
            }
            Pop => {
                let a = self.i.arg(0);
                let v = self.pop(self.i.width);
                match a {
                    Arg::Reg(Reg { class: RegClass::Seg, num }) => {
                        let v = self.b.trunc(v, Ty::I16);
                        if num == CS {
                            // Only the 8086 has this: CS changes under the
                            // next instruction.
                            let next = self.return_offset(16);
                            return self.enter_segment(v, next);
                        }
                        self.load_segment(num, v);
                    }
                    // An address based on SP uses its new value.
                    _ => {
                        let p = self.place(a);
                        self.store(p, v);
                    }
                }
            }
            Pusha => {
                let w = self.i.width;
                let sp = self.gpr(4, w);
                for n in 0..8 {
                    let v = if n == 4 { sp } else { self.gpr(n, w) };
                    self.push(v);
                }
            }
            Popa => {
                let w = self.i.width;
                for n in (0..8).rev() {
                    let v = self.pop(w);
                    if n != 4 {
                        self.set_gpr(n, v);
                    }
                }
            }
            Pushf => {
                let mut v = self.eflags();
                // VM and RF read as clear.
                v = self.b.and(v, Val::i32(!0x3_0000));
                if self.level < Level::I286 {
                    v = self.b.or(v, Val::i32(0xf000));
                }
                let v = if self.i.width == 64 { self.b.zext(v, Ty::I64) } else { self.b.trunc(v, ty(self.i.width)) };
                self.push(v);
            }
            Popf => {
                let mut v = self.pop(self.i.width);
                if v.ty() == Ty::I64 {
                    v = self.b.trunc(v, Ty::I32);
                }
                self.set_eflags(v);
            }
            Enter => self.enter(),
            Leave => {
                let bits = self.stack_bits();
                let frame = self.gpr(5, bits);
                self.set_sp(frame);
                let v = self.pop(self.i.width);
                self.set_gpr(5, v);
            }
            Les | Lds | Lss | Lfs | Lgs => {
                let seg = match self.i.op {
                    Les => ES,
                    Lds => DS,
                    Lss => SS,
                    Lfs => FS,
                    _ => GS,
                };
                let (off, selector) = self.far_pointer(self.i.arg(1));
                self.load_segment(seg, selector);
                let p = self.place(self.i.arg(0));
                self.store(p, off);
            }
            Int => {
                let Arg::Imm(n, _) = self.i.arg(0) else { unreachable!("INT takes an immediate") };
                let after = self.after();
                return self.trap(INT, n, after);
            }
            Int3 | Int1 => {
                let after = self.after();
                return self.trap(INT, if self.i.op == Int3 { 3 } else { 1 }, after);
            }
            Into => {
                let overflow = self.flag(OF_REG);
                let after = self.after();
                return self.trap_if(overflow, INT, 4, after);
            }
            Hlt => {
                let after = self.after();
                return self.trap(HALT, 0, after);
            }
            Syscall => {
                // The CPU saves the return address and flags in registers.
                self.b.set(state::gpr(1), k64(self.i.next()));
                let flags = self.eflags();
                let flags = self.b.zext(flags, Ty::I64);
                self.b.set(state::gpr(11), flags);
                let after = self.after();
                return self.trap(SYSCALL, 0, after);
            }
            Sysenter | Sysret | Sysexit => {
                let kind = match self.i.op {
                    Sysenter => 1,
                    Sysret => 2,
                    _ => 3,
                };
                let after = self.after();
                return self.trap(SYSCALL, kind, after);
            }
            Vmcall | Vmlaunch | Vmresume | Vmxoff | Vmread | Vmwrite | Vmptrld | Vmptrst | Vmclear | Vmxon | Rsm
            | Vmfunc | Invept | Invvpid | Encls | Enclu | Getsec => {
                let after = self.after();
                return self.trap(VIRTUALIZATION, self.i.opcode as u64, after);
            }
            Ud2 | Undefined => {
                let here = self.here();
                return self.trap(UNDEFINED, self.i.opcode as u64, here);
            }
            _ => return self.system(),
        }
        Flow::Next
    }

    fn jump_relative(&mut self) -> Flow {
        let Arg::Rel(t) = self.i.arg(0) else { unreachable!("a relative branch") };
        Flow::Jump(CodeAddr::new(t, self.i.mode))
    }

    /// The linear address of an offset in the current code segment.
    fn in_code_segment(&mut self, off: Val) -> Val {
        self.linear(CS, off)
    }

    /// The offset of the next instruction, as `CALL` pushes it.
    fn return_offset(&mut self, width: u8) -> Val {
        let t = ty(width);
        if !self.needs_base(CS) {
            return k(self.i.next(), t);
        }
        let base = self.b.reg(segment_base(CS), Ty::I64);
        let v = self.b.sub(k64(self.i.next()), base);
        self.b.trunc(v, t)
    }

    fn indirect(&mut self, target: Val) -> Flow {
        let mode = k(self.i.mode as u64, Ty::I8);
        match target.as_const() {
            Some(t) => Flow::Jump(CodeAddr::new(t, self.i.mode)),
            None => Flow::Indirect { target, mode, known: vec![] },
        }
    }

    /// Remove the arguments `RET n` names.
    fn release(&mut self) {
        if !self.i.has_arg(0) {
            return;
        }
        let Arg::Imm(n, _) = self.i.arg(0) else { unreachable!("RET takes an immediate") };
        let sp = self.sp();
        let sp = self.b.add(sp, k(n, sp.ty()));
        self.set_sp(sp);
    }

    /// Offset and selector of a far pointer in memory or in the instruction.
    fn far_pointer(&mut self, a: Arg) -> (Val, Val) {
        let width = ty(self.i.width);
        match a {
            Arg::Far { sel, off } => (k(off as u64, width), k(sel as u64, Ty::I16)),
            Arg::Mem(m) => {
                let at = self.address(m);
                let off = self.b.load(at, width);
                let above = self.plus(at, width.bytes() as u64);
                (off, self.b.load(above, Ty::I16))
            }
            _ => unreachable!("not a far pointer"),
        }
    }

    /// Load CS and continue at `off` in it.
    fn enter_segment(&mut self, selector: Val, off: Val) -> Flow {
        let mode = self.load_segment(CS, selector);
        let off = self.b.zext(off, Ty::I64);
        let flat = self.flat && self.i.mode != MODE_REAL && self.i.mode != MODE_16;
        let target = if flat {
            off
        } else {
            let base = self.b.reg(segment_base(CS), Ty::I64);
            self.b.add(base, off)
        };
        match (target.as_const(), mode.as_const()) {
            (Some(t), Some(m)) => Flow::Jump(CodeAddr::new(t, m as u8)),
            _ => Flow::Indirect { target, mode, known: vec![] },
        }
    }

    fn far_transfer(&mut self) -> Flow {
        let pointer = self.i.arg(0);
        let (off, selector) = self.far_pointer(pointer);
        let call = self.i.op == Op::CallFar;
        if call {
            let cs = self.b.reg(state::selector(CS), Ty::I16);
            let cs = self.b.zext(cs, ty(self.i.width));
            self.push(cs);
            let next = self.return_offset(self.i.width);
            self.push(next);
        }
        let mut flow = self.enter_segment(selector, off);
        // The target of a direct far transfer in a flat program is a good
        // guess, though the descriptor has the last word.
        if let (Flow::Indirect { known, .. }, Arg::Far { off, .. }) = (&mut flow, pointer) {
            if self.flat && self.i.mode == MODE_32 {
                known.push(CodeAddr::new(off as u64, self.i.mode));
            }
        }
        if !call {
            return flow;
        }
        let ret = self.after();
        match flow {
            Flow::Jump(target) => Flow::Call { target, ret },
            Flow::Indirect { target, mode, .. } => Flow::IndirectCall { target, mode, ret },
            other => other,
        }
    }

    /// Returning to another privilege level also restores the stack, which only
    /// 64-bit mode is assumed to do.
    fn interrupt_return(&mut self) -> Flow {
        let w = self.i.width;
        let off = self.pop(w);
        let selector = self.pop(w);
        let selector = self.b.trunc(selector, Ty::I16);
        let mut flags = self.pop(w);
        if flags.ty() == Ty::I64 {
            flags = self.b.trunc(flags, Ty::I32);
        }
        self.set_eflags(flags);
        if self.long() {
            let sp = self.pop(w);
            let ss = self.pop(w);
            let ss = self.b.trunc(ss, Ty::I16);
            self.load_segment(SS, ss);
            let sp = self.b.zext(sp, Ty::I64);
            self.set_sp(sp);
        }
        self.enter_segment(selector, off)
    }

    fn enter(&mut self) {
        let (Arg::Imm(size, _), Arg::Imm(level, _)) = (self.i.arg(0), self.i.arg(1)) else {
            unreachable!("ENTER takes immediates")
        };
        let width = self.i.width;
        let bp = self.gpr(5, width);
        self.push(bp);
        let frame = self.sp();
        let level = level & 31;
        if level > 0 {
            let bits = self.stack_bits();
            let mut link = self.gpr(5, bits);
            for _ in 1..level {
                link = self.b.sub(link, k((width / 8) as u64, link.ty()));
                let at = self.stack_address(link);
                let v = self.b.load(at, ty(width));
                self.push(v);
            }
            let t = ty(width);
            let f = if frame.ty().bits() > t.bits() { self.b.trunc(frame, t) } else { self.b.zext(frame, t) };
            self.push(f);
        }
        self.set_gpr(5, frame);
        let sp = self.sp();
        let sp = self.b.sub(sp, k(size, sp.ty()));
        self.set_sp(sp);
    }
}
