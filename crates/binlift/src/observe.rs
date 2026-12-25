//! Finding code that a program loads into memory by itself.
//!
//! We run the program for a while and take a copy of memory whenever it
//! executes something that was not there before. Each copy becomes a bank of the
//! image (see [`lift_lynx::CODE_BANKS`]), and from there on analysis works as
//! usual: it also finds code that was loaded, but did not run.
//!
//! Lifted code of a bank is used while all of it is in memory unchanged. So
//! bytes that keep changing must not be part of it. We leave out the
//! instructions they belong to, which the runtime then interprets.

use crate::registry;
use anyhow::{anyhow, Context, Result};
use lift_analysis::{discover, Options};
use lift_core::*;
use lift_lynx::{CODE_BANKS, PATCHED};
use lift_runtime::{abi, Backend, Button, Config, Frame, Host, Input, Inputs};
use mos6502_machine::{Bus, Machine, Observer};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::Range;
use std::rc::Rc;

const SIZE: usize = 0x1_0000;
/// Up to this many differences around an instruction are a change to the code.
/// More of them are other code.
const MAX_PATCH: usize = 8;
const AROUND: u16 = 64;
/// Bytes that change this often are not code, unless they are executed.
const RESTLESS: u8 = 3;
/// Give up after so many instructions that belong to no copy.
const MAX_LOST: usize = 1000;
const MAX_ROUNDS: usize = 16;

/// Memory at the time some code was first seen.
struct Copy {
    memory: Vec<u8>,
    /// Bytes that belong to executed instructions.
    code: Vec<bool>,
    /// Size of the executed instructions, by address.
    sizes: BTreeMap<u16, u8>,
    /// Instructions reached in a way that the one before does not tell.
    arrivals: BTreeSet<u16>,
    /// Not code, or no longer the same.
    volatile: BTreeSet<u16>,
}

impl Copy {
    fn new(bus: &dyn Bus) -> Copy {
        let mut volatile = BTreeSet::new();
        let contents = |a| {
            let v = bus.peek(a).filter(|_| !is_firmware(bus, a));
            if v.is_none() {
                volatile.insert(a);
            }
            v.unwrap_or(0)
        };
        let memory = (0..=0xffff).map(contents).collect();
        Copy { memory, code: vec![false; SIZE], sizes: BTreeMap::new(), arrivals: BTreeSet::new(), volatile }
    }

    fn same(&self, bus: &dyn Bus, a: u16) -> bool {
        bus.peek(a) == Some(self.memory[a as usize]) || self.volatile.contains(&a)
    }
}

fn is_firmware(bus: &dyn Bus, a: u16) -> bool {
    a >= 0xfe00 && bus.peek(0xfff9).is_some_and(|map| map & if a < 0xfff8 { 4 } else { 8 } == 0)
}

fn bytes(at: u16, len: u8) -> impl Iterator<Item = u16> {
    (0..len as u16).map(move |n| at.wrapping_add(n))
}

#[derive(Default)]
struct Watch {
    copies: Vec<Copy>,
    current: usize,
    /// Where the last instruction leads to, if that is known.
    expected: Vec<u16>,
    /// It was a return from an interrupt, which could have come at any time.
    returned: bool,
    lost: usize,
    last: Vec<u8>,
    changes: Vec<u8>,
}

impl Watch {
    /// The copy that an instruction belongs to.
    fn copy(&mut self, bus: &dyn Bus, at: u16, size: u8) -> Option<usize> {
        let fits = |c: &Copy| bytes(at, size).all(|a| c.same(bus, a));
        if let Some(c) = self.copies.get_mut(self.current) {
            if fits(c) {
                return Some(self.current);
            }
            let around = (0..2 * AROUND).map(|n| at.wrapping_sub(AROUND).wrapping_add(n));
            if around.filter(|&a| !c.same(bus, a)).count() <= MAX_PATCH {
                let changed: Vec<u16> = bytes(at, size).filter(|&a| !c.same(bus, a)).collect();
                c.volatile.extend(changed);
                return Some(self.current);
            }
        }
        let whole = |c: &Copy| (0..=0xffff).all(|a| !c.code[a as usize] || c.same(bus, a));
        if let Some(n) = self.copies.iter().position(|c| fits(c) && whole(c)) {
            return Some(n);
        }
        if self.copies.len() == CODE_BANKS {
            self.lost += 1;
            return None;
        }
        self.copies.push(Copy::new(bus));
        Some(self.copies.len() - 1)
    }

    fn step(&mut self, bus: &dyn Bus, at: u16, insn: &Lifted) {
        if self.lost > MAX_LOST {
            return;
        }
        let mut arrived = !self.returned && !self.expected.contains(&at);
        self.returned = bus.peek(at) == Some(0x40);
        self.expected.clear();
        if insn.falls_through() {
            self.expected.push(at.wrapping_add(insn.size as u16));
        }
        if let Flow::Jump(t) | Flow::Call { target: t, .. } = &insn.flow {
            self.expected.push(t.addr as u16);
        }
        if is_firmware(bus, at) {
            return;
        }
        let size = insn.size as u8;
        let Some(n) = self.copy(bus, at, size) else { return };
        arrived |= n != self.current;
        self.current = n;
        let c = &mut self.copies[n];
        if arrived {
            c.arrivals.insert(at);
        }
        if !c.code[at as usize] || !c.sizes.contains_key(&at) {
            c.sizes.insert(at, size);
            bytes(at, size).for_each(|a| c.code[a as usize] = true);
        }
    }

    fn frame(&mut self, bus: &dyn Bus) {
        let now: Vec<u8> = (0..=0xffff).map(|a| bus.peek(a).unwrap_or(0)).collect();
        self.changes.resize(SIZE, 0);
        if !self.last.is_empty() {
            for ((count, old), new) in self.changes.iter_mut().zip(&self.last).zip(&now) {
                *count = count.saturating_add((old != new) as u8);
            }
        }
        self.last = now;
    }
}

struct Shared(Rc<RefCell<Watch>>);

impl Observer for Shared {
    fn step(&mut self, bus: &dyn Bus, at: u16, insn: &Lifted) {
        self.0.borrow_mut().step(bus, at, insn);
    }
    fn frame(&mut self, bus: &dyn Bus) {
        self.0.borrow_mut().frame(bus);
    }
}

/// Presses buttons now and then to get past the title screen.
struct Player(usize);

impl Backend for Player {
    fn present(&mut self, _: Frame) -> Option<Inputs> {
        use Button::*;
        let order = [A, B, A, Right, A, Down, A, Left, B, Up, A, L];
        let mut inputs = Inputs::default();
        self.0 += 1;
        if self.0 % 20 >= 14 {
            let mut input = Input::default();
            input.press(order[self.0 / 20 % order.len()]);
            inputs[0] = input;
        }
        Some(inputs)
    }
}

fn watch(image: &Image, frames: u64) -> Result<Watch> {
    // Like the interpreter, this needs the program until the end.
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    let program = abi::Program { entry: image.entry.addr, functions: &[], data };
    let console = registry::console(&program.data).context("no runtime for this platform")?;
    let config = Config { frames: Some(frames), headless: true, mute: true, ..Config::default() };
    let host = Host::with_backend(config, Box::new(Player(0)));
    let mut machine = Machine::new(program, console, host).map_err(|e| anyhow!(e))?;
    let shared = Rc::new(RefCell::new(Watch::default()));
    machine.observer = Some(Box::new(Shared(shared.clone())));
    machine.run();
    drop(machine);
    Ok(shared.take())
}

fn image_address(copy: usize, a: u16) -> u64 {
    (copy as u64 + 1) << 16 | a as u64
}

fn volatile(copies: &[Copy]) -> Vec<Range<u64>> {
    let all = copies.iter().enumerate().flat_map(|(n, c)| c.volatile.iter().map(move |&a| image_address(n, a)));
    program::merge(all.map(|a| a..a + 1).collect())
}

/// Run the program and add the code it loads to the image. Returns where that
/// begins, as far as analysis does not find out by itself.
pub fn add_code(
    image: &mut Image,
    arch: &dyn Architecture,
    platform: &dyn Platform,
    options: &Options,
) -> Result<Vec<CodeAddr>> {
    if options.observe == 0 {
        return Ok(vec![]);
    }
    let Watch { mut copies, changes, .. } = watch(image, options.observe)?;
    if copies.is_empty() {
        return Ok(vec![]);
    }
    // A program may jump to what it has loaded since the copy was taken. What
    // was there before is not the code it means.
    let replaced: Vec<Vec<u16>> = copies
        .iter()
        .map(|c| {
            let other = |a: usize| copies.iter().any(|o| o.code[a] && o.memory[a] != c.memory[a]);
            (0..=0xffff).filter(|&a| !c.code[a as usize] && other(a as usize)).collect()
        })
        .collect();
    for ((n, c), replaced) in copies.iter_mut().enumerate().zip(replaced) {
        c.volatile.extend(replaced);
        // The zero page and the stack are never a good place to look.
        let restless = |a: &u16| *a < 0x200 || changes.get(*a as usize).is_some_and(|c| *c >= RESTLESS);
        c.volatile.extend((0..=0xffff).filter(|a| !c.code[*a as usize] && restless(a)));
        let used = |a: &usize| c.memory[*a] != 0 || c.code[*a];
        let (first, last) = ((0..SIZE).find(used).unwrap_or(0), (0..SIZE).rfind(used).unwrap_or(0));
        image.segments.push(Segment {
            name: format!("code{}", n + 1),
            addr: image_address(n, first as u16),
            bytes: c.memory[first..=last].to_vec(),
            executable: true,
            read_only: false,
        });
    }
    image.entry = CodeAddr::new(1 << 16 | image.entry.addr, 0);

    let mut options = options.clone();
    let mut entries = BTreeSet::new();
    let mut ends = vec![];
    for _ in 0..MAX_ROUNDS {
        image.volatile = volatile(&copies);
        let p = discover(arch, platform, image, &options);
        let blocks = || p.functions.values().flat_map(|f| f.blocks.values());
        let leaders: HashSet<u64> = blocks().map(|b| b.at.addr).collect();
        let insns = || blocks().flat_map(|b| &b.insns);
        let starts: HashSet<u64> = insns().map(|i| i.at.addr).collect();
        let lifted: HashSet<u64> = insns().flat_map(|i| i.at.addr..i.next().addr).collect();
        ends = insns()
            .flat_map(|i| {
                let target = match i.flow {
                    Flow::Jump(t) | Flow::Call { target: t, .. } => Some(t.addr),
                    _ => None,
                };
                target.into_iter().chain([i.next().addr])
            })
            .collect();

        let mut more = false;
        for i in insns() {
            for s in &i.body {
                // Not every change may have happened while we watched.
                if let Stmt::Store { addr: Val::Const(a @ 0..=0xffff, _), .. } = s {
                    let n = (i.at.addr >> 16) as usize - 1;
                    if lifted.contains(&image_address(n, *a as u16)) {
                        more |= copies[n].volatile.insert(*a as u16);
                    }
                }
            }
        }
        for (n, c) in copies.iter().enumerate() {
            let known = |a: u16| starts.contains(&image_address(n, a));
            let excluded = |a: u16| bytes(a, c.sizes[&a]).any(|a| c.volatile.contains(&a));
            let mut follows = None;
            for (&a, &size) in &c.sizes {
                let missing = !known(a) && !excluded(a);
                // Where code that was not found begins, and where the program
                // jumps to that which was.
                if missing && follows != Some(a)
                    || c.arrivals.contains(&a) && !excluded(a) && !leaders.contains(&image_address(n, a))
                {
                    more |= entries.insert(CodeAddr::new(image_address(n, a), 0));
                }
                follows = missing.then(|| a.wrapping_add(size as u16));
            }
        }
        if !more {
            break;
        }
        options.entries.extend(&entries);
    }

    // Tell the runtime where lifted code ends.
    let at_end = ends.iter().flat_map(|end| *end..end + 3).filter(|a| image.is_volatile(*a, 1));
    let list: BTreeSet<u64> = at_end.collect();
    if !list.is_empty() {
        image.segments.push(Segment {
            name: "patched".into(),
            addr: PATCHED,
            bytes: list.iter().flat_map(|a| (*a as u32).to_le_bytes()).collect(),
            executable: false,
            read_only: true,
        });
    }
    Ok(entries.into_iter().collect())
}
