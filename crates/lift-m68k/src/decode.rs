//! From instruction words to [`Insn`], and back to text.

use lift_core::CodeSource;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Byte,
    Word,
    Long,
}

impl Size {
    pub fn bytes(self) -> u32 {
        match self {
            Size::Byte => 1,
            Size::Word => 2,
            Size::Long => 4,
        }
    }
    fn suffix(self) -> &'static str {
        match self {
            Size::Byte => ".b",
            Size::Word => ".w",
            Size::Long => ".l",
        }
    }
}

/// The index of an indexed address: a register (0 to 15, data first), taken
/// whole or as a signed word, and a displacement.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Index {
    pub reg: u8,
    pub long: bool,
    pub disp: i8,
}

/// An operand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ea {
    None,
    D(u8),
    A(u8),
    Ind(u8),
    PostInc(u8),
    PreDec(u8),
    Disp(u8, i16),
    Indexed(u8, Index),
    AbsW(u32),
    AbsL(u32),
    /// The address that `d16(pc)` comes to.
    PcDisp(u32),
    /// The address that the index of `d8(pc,xn)` is added to, displacement
    /// included.
    PcIndexed(u32, Index),
    Imm(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shift {
    As,
    Ls,
    Rox,
    Ro,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Or,
    And,
    Sub,
    Add,
    Eor,
    Cmp,
    Move,
    MoveA,
    AddA,
    SubA,
    CmpA,
    AddX,
    SubX,
    Abcd,
    Sbcd,
    Nbcd,
    Btst,
    Bchg,
    Bclr,
    Bset,
    /// Between a data register and every other byte of memory.
    Movep,
    NegX,
    Clr,
    Neg,
    Not,
    Tst,
    Tas,
    MoveFromSr,
    MoveToCcr,
    MoveToSr,
    OrCcr,
    AndCcr,
    EorCcr,
    OrSr,
    AndSr,
    EorSr,
    Swap,
    Ext,
    Exg,
    Pea,
    Lea,
    /// The register list is the source.
    MovemStore,
    /// The register list is the source, the address the destination.
    MovemLoad,
    Mulu,
    Muls,
    Divu,
    Divs,
    Chk,
    Shift(Shift, bool),
    Scc(u8),
    Dbcc(u8),
    /// `bra` has condition 0.
    Bcc(u8),
    Bsr,
    Jmp,
    Jsr,
    Rts,
    Rtr,
    Rte,
    Link,
    Unlk,
    MoveToUsp,
    MoveFromUsp,
    Trap,
    Trapv,
    /// Not an instruction: the source is the number of the exception.
    Illegal,
    Reset,
    Nop,
    Stop,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Insn {
    pub op: Op,
    pub size: Size,
    pub src: Ea,
    pub dst: Ea,
    /// Bytes, extension words included.
    pub len: u32,
}

pub const CONDITIONS: [&str; 16] =
    ["t", "f", "hi", "ls", "cc", "cs", "ne", "eq", "vc", "vs", "pl", "mi", "ge", "lt", "gt", "le"];

struct Words<'a> {
    code: &'a dyn CodeSource,
    at: u32,
    next: u32,
}

impl Words<'_> {
    fn word(&mut self) -> Option<u16> {
        let w = self.code.fetch16(self.next as u64)?;
        self.next += 2;
        Some(w)
    }
    fn long(&mut self) -> Option<u32> {
        Some((self.word()? as u32) << 16 | self.word()? as u32)
    }
    fn immediate(&mut self, size: Size) -> Option<Ea> {
        Some(Ea::Imm(match size {
            Size::Byte => self.word()? as u32 & 0xff,
            Size::Word => self.word()? as u32,
            Size::Long => self.long()?,
        }))
    }
    fn index(&mut self) -> Option<Index> {
        let w = self.word()?;
        Some(Index { reg: (w >> 12) as u8, long: w & 0x800 != 0, disp: w as i8 })
    }
    /// The operand of the six-bit field `mode` and `reg`, if there is one.
    fn ea(&mut self, mode: u16, reg: u16, size: Size) -> Option<Option<Ea>> {
        let r = reg as u8;
        Some(Some(match (mode, reg) {
            (0, _) => Ea::D(r),
            // Address registers cannot be used a byte at a time.
            (1, _) if size == Size::Byte => return Some(None),
            (1, _) => Ea::A(r),
            (2, _) => Ea::Ind(r),
            (3, _) => Ea::PostInc(r),
            (4, _) => Ea::PreDec(r),
            (5, _) => Ea::Disp(r, self.word()? as i16),
            (6, _) => Ea::Indexed(r, self.index()?),
            (7, 0) => Ea::AbsW(self.word()? as i16 as u32),
            (7, 1) => Ea::AbsL(self.long()?),
            (7, 2) => {
                let base = self.next;
                Ea::PcDisp(base.wrapping_add(self.word()? as i16 as u32) & 0xff_ffff)
            }
            (7, 3) => {
                let base = self.next;
                let x = self.index()?;
                Ea::PcIndexed(base.wrapping_add(x.disp as u32) & 0xff_ffff, x)
            }
            (7, 4) => self.immediate(size)?,
            _ => return Some(None),
        }))
    }
}

/// Which operands an instruction accepts.
#[derive(Clone, Copy)]
enum Class {
    Any,
    /// Anything but an address register.
    Data,
    /// Data that can be written.
    DataAlterable,
    /// Memory that can be written.
    MemoryAlterable,
    Alterable,
    /// Memory with an address of its own, so no increments or immediates.
    Control,
}

fn allows(class: Class, ea: Ea) -> bool {
    use Ea::*;
    let written = !matches!(ea, PcDisp(_) | PcIndexed(..) | Imm(_));
    match class {
        Class::Any => true,
        Class::Data => !matches!(ea, A(_)),
        Class::DataAlterable => written && !matches!(ea, A(_)),
        Class::MemoryAlterable => written && !matches!(ea, A(_) | D(_)),
        Class::Alterable => written,
        Class::Control => !matches!(ea, D(_) | A(_) | PostInc(_) | PreDec(_) | Imm(_)),
    }
}

/// Decode the instruction at `at`. `None` only if its words cannot be fetched.
pub fn decode(code: &dyn CodeSource, at: u32) -> Option<Insn> {
    let mut w = Words { code, at, next: at };
    // There is no code at odd addresses.
    if at & 1 != 0 {
        return Some(Insn { op: Op::Illegal, size: Size::Word, src: Ea::Imm(3), dst: Ea::None, len: 2 });
    }
    let op = w.word()?;
    Some(match instruction(&mut w, op)? {
        Some((o, size, src, dst)) => Insn { op: o, size, src, dst, len: w.next - w.at },
        None => {
            let vector = match op >> 12 {
                0xa => 10,
                0xf => 11,
                _ => 4,
            };
            Insn { op: Op::Illegal, size: Size::Word, src: Ea::Imm(vector), dst: Ea::None, len: 2 }
        }
    })
}

type Decoded = (Op, Size, Ea, Ea);

/// The outer `None`: the words end; the inner one: no such instruction.
fn instruction(w: &mut Words, op: u16) -> Option<Option<Decoded>> {
    let (mode, reg, rx) = (op >> 3 & 7, op & 7, (op >> 9 & 7) as u8);
    let ry = reg as u8;
    let size = match op >> 6 & 3 {
        0 => Size::Byte,
        1 => Size::Word,
        _ => Size::Long,
    };
    let sized = op >> 6 & 3 != 3;

    macro_rules! none {
        () => {
            return Some(None)
        };
    }
    /// The operand in the low six bits, of a size and a class.
    macro_rules! ea {
        ($size:expr, $class:ident) => {
            match w.ea(mode, reg, $size)? {
                Some(e) if allows(Class::$class, e) => e,
                _ => none!(),
            }
        };
    }
    macro_rules! is {
        ($op:expr, $size:expr, $src:expr, $dst:expr) => {
            return Some(Some(($op, $size, $src, $dst)))
        };
    }
    let quick = |n: u8| if n == 0 { 8 } else { n as u32 };

    match op >> 12 {
        0x0 => {
            if op & 0x0100 != 0 && mode == 1 {
                let size = if op & 0x40 != 0 { Size::Long } else { Size::Word };
                let memory = Ea::Disp(ry, w.word()? as i16);
                if op & 0x80 != 0 {
                    is!(Op::Movep, size, Ea::D(rx), memory);
                }
                is!(Op::Movep, size, memory, Ea::D(rx));
            }
            let bit = [Op::Btst, Op::Bchg, Op::Bclr, Op::Bset][(op >> 6 & 3) as usize];
            if op & 0x0100 != 0 || rx == 4 {
                let number = if op & 0x0100 != 0 { Ea::D(rx) } else { w.immediate(Size::Byte)? };
                let size = if mode == 0 { Size::Long } else { Size::Byte };
                let target = match (bit, number) {
                    (Op::Btst, Ea::Imm(_)) => {
                        let e = ea!(size, Data);
                        if matches!(e, Ea::Imm(_)) {
                            none!();
                        }
                        e
                    }
                    (Op::Btst, _) => ea!(size, Data),
                    _ => ea!(size, DataAlterable),
                };
                is!(bit, size, number, target);
            }
            let o = [Some(Op::Or), Some(Op::And), Some(Op::Sub), Some(Op::Add), None, Some(Op::Eor), Some(Op::Cmp), None];
            let Some(o) = o[rx as usize] else { none!() };
            if !sized {
                none!();
            }
            let src = w.immediate(size)?;
            if mode == 7 && reg == 4 {
                let special = match (o, size) {
                    (Op::Or, Size::Byte) => Op::OrCcr,
                    (Op::And, Size::Byte) => Op::AndCcr,
                    (Op::Eor, Size::Byte) => Op::EorCcr,
                    (Op::Or, Size::Word) => Op::OrSr,
                    (Op::And, Size::Word) => Op::AndSr,
                    (Op::Eor, Size::Word) => Op::EorSr,
                    _ => none!(),
                };
                is!(special, size, src, Ea::None);
            }
            let dst = if o == Op::Cmp { ea!(size, Data) } else { ea!(size, DataAlterable) };
            if matches!(dst, Ea::Imm(_)) {
                none!();
            }
            is!(o, size, src, dst);
        }
        0x1..=0x3 => {
            let size = [Size::Byte, Size::Long, Size::Word][(op >> 12) as usize - 1];
            let src = ea!(size, Any);
            let to = op >> 6 & 7;
            if to == 1 {
                if size == Size::Byte {
                    none!();
                }
                is!(Op::MoveA, size, src, Ea::A(rx));
            }
            let Some(dst) = w.ea(to, rx as u16, size)?.filter(|&e| allows(Class::DataAlterable, e)) else { none!() };
            is!(Op::Move, size, src, dst);
        }
        0x4 => {
            if op & 0x01c0 == 0x01c0 {
                let e = ea!(Size::Long, Control);
                is!(Op::Lea, Size::Long, e, Ea::A(rx));
            }
            if op & 0x01c0 == 0x0180 {
                let bound = ea!(Size::Word, Data);
                is!(Op::Chk, Size::Word, bound, Ea::D(rx));
            }
            match op {
                0x4afc => none!(),
                0x4e70 => is!(Op::Reset, Size::Word, Ea::None, Ea::None),
                0x4e71 => is!(Op::Nop, Size::Word, Ea::None, Ea::None),
                0x4e72 => {
                    let sr = w.immediate(Size::Word)?;
                    is!(Op::Stop, Size::Word, sr, Ea::None);
                }
                0x4e73 => is!(Op::Rte, Size::Long, Ea::None, Ea::None),
                0x4e75 => is!(Op::Rts, Size::Long, Ea::None, Ea::None),
                0x4e76 => is!(Op::Trapv, Size::Word, Ea::None, Ea::None),
                0x4e77 => is!(Op::Rtr, Size::Long, Ea::None, Ea::None),
                _ => {}
            }
            match op & 0xfff8 {
                0x4e40 | 0x4e48 => is!(Op::Trap, Size::Word, Ea::Imm(32 + (op & 15) as u32), Ea::None),
                0x4e50 => {
                    let d = w.word()? as i16 as u32;
                    is!(Op::Link, Size::Long, Ea::Imm(d), Ea::A(ry));
                }
                0x4e58 => is!(Op::Unlk, Size::Long, Ea::None, Ea::A(ry)),
                0x4e60 => is!(Op::MoveToUsp, Size::Long, Ea::A(ry), Ea::None),
                0x4e68 => is!(Op::MoveFromUsp, Size::Long, Ea::None, Ea::A(ry)),
                0x4840 => is!(Op::Swap, Size::Long, Ea::None, Ea::D(ry)),
                0x4880 => is!(Op::Ext, Size::Word, Ea::None, Ea::D(ry)),
                0x48c0 => is!(Op::Ext, Size::Long, Ea::None, Ea::D(ry)),
                _ => {}
            }
            match op & 0xffc0 {
                0x4e80 => {
                    let e = ea!(Size::Long, Control);
                    is!(Op::Jsr, Size::Long, e, Ea::None);
                }
                0x4ec0 => {
                    let e = ea!(Size::Long, Control);
                    is!(Op::Jmp, Size::Long, e, Ea::None);
                }
                0x4840 => {
                    let e = ea!(Size::Long, Control);
                    is!(Op::Pea, Size::Long, e, Ea::None);
                }
                0x4880 | 0x48c0 | 0x4c80 | 0x4cc0 => {
                    let size = if op & 0x40 != 0 { Size::Long } else { Size::Word };
                    let list = w.immediate(Size::Word)?;
                    if op & 0x400 == 0 {
                        let to = match mode {
                            4 => Ea::PreDec(ry),
                            _ => ea!(size, Control),
                        };
                        if !allows(Class::Alterable, to) {
                            none!();
                        }
                        is!(Op::MovemStore, size, list, to);
                    }
                    let from = match mode {
                        3 => Ea::PostInc(ry),
                        _ => ea!(size, Control),
                    };
                    is!(Op::MovemLoad, size, list, from);
                }
                0x40c0 => {
                    let e = ea!(Size::Word, DataAlterable);
                    is!(Op::MoveFromSr, Size::Word, Ea::None, e);
                }
                0x44c0 => {
                    let e = ea!(Size::Word, Data);
                    is!(Op::MoveToCcr, Size::Word, e, Ea::None);
                }
                0x46c0 => {
                    let e = ea!(Size::Word, Data);
                    is!(Op::MoveToSr, Size::Word, e, Ea::None);
                }
                0x4800 => {
                    let e = ea!(Size::Byte, DataAlterable);
                    is!(Op::Nbcd, Size::Byte, Ea::None, e);
                }
                0x4ac0 => {
                    let e = ea!(Size::Byte, DataAlterable);
                    is!(Op::Tas, Size::Byte, Ea::None, e);
                }
                _ => {}
            }
            let o = match op & 0xff00 {
                0x4000 => Op::NegX,
                0x4200 => Op::Clr,
                0x4400 => Op::Neg,
                0x4600 => Op::Not,
                0x4a00 => Op::Tst,
                _ => none!(),
            };
            if !sized {
                none!();
            }
            let e = ea!(size, DataAlterable);
            is!(o, size, Ea::None, e);
        }
        0x5 => {
            if !sized {
                let cc = (op >> 8 & 15) as u8;
                if mode == 1 {
                    let base = w.next;
                    let target = base.wrapping_add(w.word()? as i16 as u32) & 0xff_ffff;
                    is!(Op::Dbcc(cc), Size::Word, Ea::AbsL(target), Ea::D(ry));
                }
                let e = ea!(Size::Byte, DataAlterable);
                is!(Op::Scc(cc), Size::Byte, Ea::None, e);
            }
            let o = if op & 0x100 != 0 { Op::Sub } else { Op::Add };
            let dst = ea!(size, Alterable);
            let src = Ea::Imm(quick(rx));
            if let Ea::A(_) = dst {
                // The whole register changes, whatever the size says.
                let o = if o == Op::Sub { Op::SubA } else { Op::AddA };
                is!(o, Size::Long, src, dst);
            }
            is!(o, size, src, dst);
        }
        0x6 => {
            let cc = (op >> 8 & 15) as u8;
            let base = w.next;
            let (disp, size) = match op as u8 {
                0 => (w.word()? as i16 as u32, Size::Word),
                short => (short as i8 as u32, Size::Byte),
            };
            let target = base.wrapping_add(disp) & 0xff_ffff;
            let o = if cc == 1 { Op::Bsr } else { Op::Bcc(cc) };
            is!(o, size, Ea::AbsL(target), Ea::None);
        }
        0x7 => {
            if op & 0x100 != 0 {
                none!();
            }
            is!(Op::Move, Size::Long, Ea::Imm(op as i8 as u32), Ea::D(rx));
        }
        0x8 | 0xc => {
            let and = op >> 12 == 0xc;
            if !sized {
                let o = match (and, op & 0x100 != 0) {
                    (false, false) => Op::Divu,
                    (false, true) => Op::Divs,
                    (true, false) => Op::Mulu,
                    (true, true) => Op::Muls,
                };
                let e = ea!(Size::Word, Data);
                is!(o, Size::Word, e, Ea::D(rx));
            }
            if op & 0x01f0 == 0x0100 {
                let o = if and { Op::Abcd } else { Op::Sbcd };
                if op & 8 != 0 {
                    is!(o, Size::Byte, Ea::PreDec(ry), Ea::PreDec(rx));
                }
                is!(o, Size::Byte, Ea::D(ry), Ea::D(rx));
            }
            if and {
                match op & 0x01f8 {
                    0x0140 => is!(Op::Exg, Size::Long, Ea::D(rx), Ea::D(ry)),
                    0x0148 => is!(Op::Exg, Size::Long, Ea::A(rx), Ea::A(ry)),
                    0x0188 => is!(Op::Exg, Size::Long, Ea::D(rx), Ea::A(ry)),
                    _ => {}
                }
            }
            let o = if and { Op::And } else { Op::Or };
            if op & 0x100 != 0 {
                let e = ea!(size, MemoryAlterable);
                is!(o, size, Ea::D(rx), e);
            }
            let e = ea!(size, Data);
            is!(o, size, e, Ea::D(rx));
        }
        0x9 | 0xd => {
            let add = op >> 12 == 0xd;
            if !sized {
                let size = if op & 0x100 != 0 { Size::Long } else { Size::Word };
                let e = ea!(size, Any);
                is!(if add { Op::AddA } else { Op::SubA }, size, e, Ea::A(rx));
            }
            let o = if add { Op::Add } else { Op::Sub };
            if op & 0x100 != 0 {
                if mode <= 1 {
                    let o = if add { Op::AddX } else { Op::SubX };
                    if mode == 1 {
                        is!(o, size, Ea::PreDec(ry), Ea::PreDec(rx));
                    }
                    is!(o, size, Ea::D(ry), Ea::D(rx));
                }
                let e = ea!(size, MemoryAlterable);
                is!(o, size, Ea::D(rx), e);
            }
            let e = ea!(size, Any);
            is!(o, size, e, Ea::D(rx));
        }
        0xb => {
            if !sized {
                let size = if op & 0x100 != 0 { Size::Long } else { Size::Word };
                let e = ea!(size, Any);
                is!(Op::CmpA, size, e, Ea::A(rx));
            }
            if op & 0x100 != 0 {
                if mode == 1 {
                    is!(Op::Cmp, size, Ea::PostInc(ry), Ea::PostInc(rx));
                }
                let e = ea!(size, DataAlterable);
                is!(Op::Eor, size, Ea::D(rx), e);
            }
            let e = ea!(size, Any);
            is!(Op::Cmp, size, e, Ea::D(rx));
        }
        0xe => {
            let left = op & 0x100 != 0;
            let kind = |n: u16| [Shift::As, Shift::Ls, Shift::Rox, Shift::Ro][n as usize & 3];
            if !sized {
                if op & 0x800 != 0 {
                    none!();
                }
                let e = ea!(Size::Word, MemoryAlterable);
                is!(Op::Shift(kind(op >> 9), left), Size::Word, Ea::Imm(1), e);
            }
            let count = if op & 0x20 != 0 { Ea::D(rx) } else { Ea::Imm(quick(rx)) };
            is!(Op::Shift(kind(op >> 3), left), size, count, Ea::D(ry));
        }
        _ => none!(),
    }
}

fn register(n: u8) -> String {
    match n {
        0..=7 => format!("d{n}"),
        15 => "sp".into(),
        _ => format!("a{}", n - 8),
    }
}

fn signed(v: i32) -> String {
    if v < 0 {
        format!("-${:x}", -(v as i64))
    } else {
        format!("${v:x}")
    }
}

fn operand(e: Ea) -> String {
    let a = |n: u8| register(8 + n);
    let index = |x: Index| format!("{}.{}", register(x.reg), if x.long { 'l' } else { 'w' });
    match e {
        Ea::None => String::new(),
        Ea::D(n) => register(n),
        Ea::A(n) => a(n),
        Ea::Ind(n) => format!("({})", a(n)),
        Ea::PostInc(n) => format!("({})+", a(n)),
        Ea::PreDec(n) => format!("-({})", a(n)),
        Ea::Disp(n, d) => format!("{}({})", signed(d as i32), a(n)),
        Ea::Indexed(n, x) => format!("{}({},{})", signed(x.disp as i32), a(n), index(x)),
        Ea::AbsW(v) => format!("(${:04x}).w", v & 0xffff),
        Ea::AbsL(v) => format!("${v:06x}"),
        Ea::PcDisp(v) => format!("${v:06x}(pc)"),
        Ea::PcIndexed(v, x) => format!("${v:06x}(pc,{})", index(x)),
        Ea::Imm(v) => format!("#${v:x}"),
    }
}

/// The registers of a `movem` list. With `-(an)` the list is written backwards.
pub fn movem_registers(list: u16, backwards: bool) -> Vec<u8> {
    (0..16).filter(|&n| list >> if backwards { 15 - n } else { n } & 1 != 0).collect()
}

impl Insn {
    pub fn text(&self) -> String {
        let cond = |c: u8| CONDITIONS[c as usize];
        let sized = |name: &str| format!("{name}{}", self.size.suffix());
        let name = match self.op {
            Op::Or => sized("or"),
            Op::And => sized("and"),
            Op::Sub => sized("sub"),
            Op::Add => sized("add"),
            Op::Eor => sized("eor"),
            Op::Cmp => sized("cmp"),
            Op::Move => sized("move"),
            Op::MoveA => sized("movea"),
            Op::AddA => sized("adda"),
            Op::SubA => sized("suba"),
            Op::CmpA => sized("cmpa"),
            Op::AddX => sized("addx"),
            Op::SubX => sized("subx"),
            Op::Abcd => "abcd".into(),
            Op::Sbcd => "sbcd".into(),
            Op::Nbcd => "nbcd".into(),
            Op::Btst => "btst".into(),
            Op::Bchg => "bchg".into(),
            Op::Bclr => "bclr".into(),
            Op::Bset => "bset".into(),
            Op::Movep => sized("movep"),
            Op::NegX => sized("negx"),
            Op::Clr => sized("clr"),
            Op::Neg => sized("neg"),
            Op::Not => sized("not"),
            Op::Tst => sized("tst"),
            Op::Tas => "tas".into(),
            Op::MoveFromSr => return format!("move sr,{}", operand(self.dst)),
            Op::MoveToCcr => return format!("move {},ccr", operand(self.src)),
            Op::MoveToSr => return format!("move {},sr", operand(self.src)),
            Op::OrCcr => return format!("ori {},ccr", operand(self.src)),
            Op::AndCcr => return format!("andi {},ccr", operand(self.src)),
            Op::EorCcr => return format!("eori {},ccr", operand(self.src)),
            Op::OrSr => return format!("ori {},sr", operand(self.src)),
            Op::AndSr => return format!("andi {},sr", operand(self.src)),
            Op::EorSr => return format!("eori {},sr", operand(self.src)),
            Op::Swap => "swap".into(),
            Op::Ext => sized("ext"),
            Op::Exg => "exg".into(),
            Op::Pea => "pea".into(),
            Op::Lea => "lea".into(),
            Op::MovemStore | Op::MovemLoad => {
                let Ea::Imm(list) = self.src else { unreachable!() };
                let backwards = matches!(self.dst, Ea::PreDec(_));
                let list: Vec<String> = movem_registers(list as u16, backwards).into_iter().map(register).collect();
                let (list, at) = (list.join("/"), operand(self.dst));
                return match self.op {
                    Op::MovemStore => format!("{} {list},{at}", sized("movem")),
                    _ => format!("{} {at},{list}", sized("movem")),
                };
            }
            Op::Mulu => "mulu.w".into(),
            Op::Muls => "muls.w".into(),
            Op::Divu => "divu.w".into(),
            Op::Divs => "divs.w".into(),
            Op::Chk => "chk.w".into(),
            Op::Shift(kind, left) => {
                let kind = match kind {
                    Shift::As => "as",
                    Shift::Ls => "ls",
                    Shift::Rox => "rox",
                    Shift::Ro => "ro",
                };
                sized(&format!("{kind}{}", if left { 'l' } else { 'r' }))
            }
            Op::Scc(c) => format!("s{}", cond(c)),
            Op::Dbcc(c) => return format!("db{} {},{}", cond(c), operand(self.dst), operand(self.src)),
            Op::Bcc(0) => "bra".into(),
            Op::Bcc(c) => format!("b{}", cond(c)),
            Op::Bsr => "bsr".into(),
            Op::Jmp => "jmp".into(),
            Op::Jsr => "jsr".into(),
            Op::Rts => "rts".into(),
            Op::Rtr => "rtr".into(),
            Op::Rte => "rte".into(),
            Op::Link => return format!("link {},#{}", operand(self.dst), signed(self.link_offset())),
            Op::Unlk => "unlk".into(),
            Op::MoveToUsp => return format!("move {},usp", operand(self.src)),
            Op::MoveFromUsp => return format!("move usp,{}", operand(self.dst)),
            Op::Trap => {
                let Ea::Imm(v) = self.src else { unreachable!() };
                return format!("trap #{}", v - 32);
            }
            Op::Trapv => "trapv".into(),
            Op::Illegal => "illegal".into(),
            Op::Reset => "reset".into(),
            Op::Nop => "nop".into(),
            Op::Stop => "stop".into(),
        };
        let operands: Vec<String> = [self.src, self.dst]
            .into_iter()
            .filter(|&e| e != Ea::None && self.op != Op::Illegal)
            // A shift of memory is always by one.
            .skip(usize::from(matches!(self.op, Op::Shift(..)) && !matches!(self.dst, Ea::D(_))))
            .map(operand)
            .collect();
        if operands.is_empty() {
            name
        } else {
            format!("{name} {}", operands.join(","))
        }
    }

    fn link_offset(&self) -> i32 {
        match self.src {
            Ea::Imm(v) => v as i32,
            _ => 0,
        }
    }
}
