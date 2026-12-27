//! Finding code that a program loads into memory by itself.
//!
//! We run the program for a while and take a copy of memory whenever it
//! executes something that was not there before. If the memory of the console
//! is divided into banks, that is a copy of one of them. Each becomes a bank of
//! the image (see [`lift_lynx::CODE_BANKS`] and [`lift_pce::CODE_BANKS`]), and
//! from there on analysis works as usual: it also finds code that was loaded,
//! but did not run.
//!
//! Lifted code of a bank is used while all of it is in memory unchanged. So
//! bytes that keep changing must not be part of it. Lifted code reads operands
//! that change from memory. Instructions whose opcode changes are left out, and
//! the runtime interprets them.

use crate::{progress, registry};
use anyhow::{anyhow, Context, Result};
use lift_analysis::{discover, Options};
use lift_core::*;
use lift_runtime::{abi, Backend, Button, Config, Explorer, Frame, Host, Input, Inputs};
use mos6502_machine::{Bus, Machine, Observer};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

/// How a console sees memory that code can be loaded to.
struct Layout {
    /// Bytes in a bank.
    size: usize,
    /// Copies of the same bank that can be told apart.
    copies: usize,
    /// The bank that is at an address, if it is memory of that kind.
    bank: fn(&dyn Bus, u16) -> Option<u32>,
    /// The image bank for a copy.
    image: fn(u32, usize) -> u32,
    /// Where the zero page is. The stack follows.
    zero_page: u16,
    /// The list of bytes that change.
    patched: u64,
    /// What to press to get past the title screen.
    buttons: &'static [Button],
}

const LYNX: Layout = Layout {
    size: 0x1_0000,
    copies: lift_lynx::CODE_BANKS,
    bank: |bus, a| (!is_firmware(bus, a)).then_some(0),
    image: |_, n| n as u32 + 1,
    zero_page: 0,
    patched: lift_lynx::PATCHED,
    buttons: {
        use Button::*;
        &[A, B, A, Right, A, Down, A, Left, B, Up, A, L]
    },
};

const PC_ENGINE: Layout = Layout {
    size: lift_pce::BANK,
    copies: 32,
    bank: |bus, a| {
        let bank = (bus.resolve(a) >> 16).checked_sub(lift_pce::OTHER_BANKS)?;
        bus.peek(a).map(|_| bank)
    },
    image: |bank, n| lift_pce::CODE_BANKS + (bank << 5) + n as u32,
    zero_page: 0x2000,
    patched: lift_pce::PATCHED,
    buttons: {
        use Button::*;
        &[Start, A, Start, A, Right, Start, B, Down, Start, A, Left, Up]
    },
};

/// How the program is watched, if it is of a kind that needs that.
fn layout(image: &Image, options: &Options) -> Option<&'static Layout> {
    match image.platform {
        PlatformId::Lynx => Some(&LYNX),
        PlatformId::PcEngine if options.disc.is_some() => Some(&PC_ENGINE),
        _ => None,
    }
}

/// Up to this many differences around an instruction are a change to the code.
/// More of them are other code.
const MAX_PATCH: usize = 8;
const AROUND: u16 = 64;
/// Bytes that change this often are not code, unless they are executed.
const RESTLESS: u8 = 3;
/// Give up after so many instructions that belong to no copy.
const MAX_LOST: usize = 1000;
const MAX_ROUNDS: usize = 16;

/// Memory at the time some code was first seen. Places in it are CPU addresses.
struct Copy {
    /// Which memory it is, and where it was mapped.
    bank: u32,
    base: u16,
    /// Its bank in the image.
    image: u32,
    memory: Vec<u8>,
    /// Bytes that belong to executed instructions.
    code: Vec<bool>,
    /// Size of the executed instructions, by address.
    sizes: BTreeMap<u16, u8>,
    /// Instructions reached in a way that the one before does not tell.
    arrivals: BTreeSet<u16>,
    /// Where jumps and calls went: from, to.
    targets: BTreeSet<(u16, u16)>,
    /// Not code, or no longer the same.
    volatile: BTreeSet<u16>,
}

impl Copy {
    fn new(bus: &dyn Bus, layout: &Layout, bank: u32, base: u16, image: u32) -> Copy {
        let mut volatile = BTreeSet::new();
        let contents = |a| {
            let v = bus.peek(a).filter(|_| (layout.bank)(bus, a) == Some(bank));
            if v.is_none() {
                volatile.insert(a);
            }
            v.unwrap_or(0)
        };
        let memory: Vec<u8> = addresses(base, layout.size).map(contents).collect();
        Copy {
            bank,
            base,
            image,
            memory,
            code: vec![false; layout.size],
            sizes: BTreeMap::new(),
            arrivals: BTreeSet::new(),
            targets: BTreeSet::new(),
            volatile,
        }
    }

    fn addresses(&self) -> impl Iterator<Item = u16> {
        addresses(self.base, self.memory.len())
    }
    fn at(&self, a: u16) -> usize {
        (a - self.base) as usize
    }
    fn is_code(&self, a: u16) -> bool {
        self.code[self.at(a)]
    }
    fn byte(&self, a: u16) -> Option<u8> {
        self.memory.get(a.wrapping_sub(self.base) as usize).copied()
    }

    /// Whether memory still has this byte. The bank must be mapped as it was.
    fn same(&self, bus: &dyn Bus, a: u16) -> bool {
        bus.peek(a) == Some(self.memory[self.at(a)]) || self.volatile.contains(&a)
    }

    fn image_address(&self, a: u16) -> u64 {
        (self.image as u64) << 16 | a as u64
    }
}

fn addresses(base: u16, size: usize) -> impl Iterator<Item = u16> {
    (0..size).map(move |n| base + n as u16)
}

/// The firmware of the Lynx, which is not part of the program.
fn is_firmware(bus: &dyn Bus, a: u16) -> bool {
    a >= 0xfe00 && bus.peek(0xfff9).is_some_and(|map| map & if a < 0xfff8 { 4 } else { 8 } == 0)
}

fn bytes(at: u16, len: u8) -> impl Iterator<Item = u16> {
    (0..len as u16).map(move |n| at.wrapping_add(n))
}

struct Watch {
    layout: &'static Layout,
    copies: Vec<Copy>,
    /// The copy that was last used of each bank at each place.
    recent: HashMap<(u32, u16), usize>,
    /// That of the last instruction.
    current: Option<usize>,
    /// Where the last instruction leads to, if that is known.
    expected: Vec<u16>,
    /// It was a return from an interrupt, which could have come at any time.
    returned: bool,
    lost: usize,
    /// Contents of each bank at the last picture, and how often each byte has
    /// changed from one to the next.
    last: HashMap<u32, (Vec<u8>, Vec<u8>)>,
}

impl Watch {
    fn new(layout: &'static Layout) -> Watch {
        Watch {
            layout,
            copies: vec![],
            recent: HashMap::new(),
            current: None,
            expected: vec![],
            returned: false,
            lost: 0,
            last: HashMap::new(),
        }
    }

    /// The copy that an instruction belongs to.
    fn copy(&mut self, bus: &dyn Bus, at: u16, size: u8) -> Option<usize> {
        let bank = (self.layout.bank)(bus, at)?;
        let mask = !(self.layout.size - 1) as u16;
        let (base, layout) = (at & mask, self.layout);
        let inside = |a: u16| a & mask == base;
        if !inside(at.wrapping_add(size as u16 - 1)) {
            // Partly in another bank, which may be any.
            return None;
        }
        let fits = |c: &Copy| bytes(at, size).all(|a| c.same(bus, a));
        if let Some(&recent) = self.recent.get(&(bank, base)) {
            let c = &mut self.copies[recent];
            if fits(c) {
                return Some(recent);
            }
            let around = (0..2 * AROUND).map(|n| at.wrapping_sub(AROUND).wrapping_add(n)).filter(|a| inside(*a));
            if around.filter(|&a| !c.same(bus, a)).count() <= MAX_PATCH {
                let changed: Vec<u16> = bytes(at, size).filter(|&a| !c.same(bus, a)).collect();
                c.volatile.extend(changed);
                return Some(recent);
            }
        }
        let whole = |c: &Copy| c.addresses().all(|a| !c.is_code(a) || c.same(bus, a));
        let here = |c: &Copy| c.bank == bank && c.base == base;
        let found = self.copies.iter().position(|c| here(c) && fits(c) && whole(c));
        let n = match found {
            Some(n) => n,
            None => {
                let count = self.copies.iter().filter(|c| c.bank == bank).count();
                if count == layout.copies {
                    self.lost += 1;
                    return None;
                }
                self.copies.push(Copy::new(bus, layout, bank, base, (layout.image)(bank, count)));
                self.copies.len() - 1
            }
        };
        self.recent.insert((bank, base), n);
        Some(n)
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
        let size = insn.size as u8;
        let copy = self.copy(bus, at, size);
        arrived |= copy != self.current;
        self.current = copy;
        let Some(n) = copy else { return };
        let c = &mut self.copies[n];
        if arrived {
            c.arrivals.insert(at);
        }
        if let Flow::Jump(t) | Flow::Call { target: t, .. } = &insn.flow {
            c.targets.insert((at, t.addr as u16));
        }
        if !c.is_code(at) || !c.sizes.contains_key(&at) {
            c.sizes.insert(at, size);
            let first = c.at(at);
            c.code[first..first + size as usize].fill(true);
        }
    }

    fn frame(&mut self, bus: &dyn Bus) {
        let size = self.layout.size;
        for base in (0..0x1_0000).step_by(size).map(|b| b as u16) {
            let Some(bank) = (self.layout.bank)(bus, base) else { continue };
            let now: Vec<u8> = addresses(base, size).map(|a| bus.peek(a).unwrap_or(0)).collect();
            let (last, changes) = self.last.entry(bank).or_insert_with(|| (now.clone(), vec![0; size]));
            for ((count, old), new) in changes.iter_mut().zip(&*last).zip(&now) {
                *count = count.saturating_add((old != new) as u8);
            }
            *last = now;
        }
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
struct Player {
    order: &'static [Button],
    frame: usize,
}

impl Backend for Player {
    fn present(&mut self, _: Frame) -> Option<Inputs> {
        let mut inputs = Inputs::default();
        self.frame += 1;
        if self.frame % 20 >= 14 {
            let mut input = Input::default();
            input.press(self.order[self.frame / 20 % self.order.len()]);
            inputs[0] = input;
        }
        Some(inputs)
    }
}

fn watch(image: &Image, layout: &'static Layout, options: &Options) -> Result<Watch> {
    // Like the interpreter, this needs the program until the end.
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    let program = abi::Program { entry: image.entry.addr, functions: &[], data };
    let console = registry::console(&program.data).context("no runtime for this platform")?;
    let config = Config {
        frames: Some(options.observe),
        headless: true,
        mute: true,
        disc: options.disc.clone(),
        ..Config::default()
    };
    let host = Host::with_backend(config, Box::new(Player { order: layout.buttons, frame: 0 }));
    let mut machine = Machine::new(program, console, host).map_err(|e| anyhow!(e))?;
    let shared = Rc::new(RefCell::new(Watch::new(layout)));
    machine.observer = Some(Box::new(Shared(shared.clone())));
    machine.run();
    drop(machine);
    Ok(Rc::into_inner(shared).context("the program is still being watched")?.into_inner())
}

fn volatile(copies: &[Copy]) -> Vec<Range<u64>> {
    let all = copies.iter().flat_map(|c| c.volatile.iter().map(|&a| c.image_address(a)));
    program::merge(all.map(|a| a..a + 1).collect())
}

fn trial_run(options: &Options) {
    progress::step(format_args!("running the program for {} frames to find code", options.observe));
}

/// A Mega Drive program is all in its ROM. Running it shows where computed
/// jumps and calls lead.
fn add_mega_drive_code(
    image: &Image,
    arch: &dyn Architecture,
    platform: &dyn Platform,
    options: &Options,
    ram: &mut Ram,
) -> Result<Vec<CodeAddr>> {
    if options.observe == 0 {
        return Ok(vec![]);
    }
    trial_run(options);
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    let program = abi::Program { entry: image.entry.addr, functions: &[], data };
    let seen = megadrive_machine::observe(program, options.observe).map_err(|e| anyhow!(e))?;
    ram.banks = seen.switched;
    let mut arrivals = seen.arrivals;
    // Code that was copied to RAM is left to the interpreter.
    arrivals.retain(|a| image.is_executable(a.addr));
    Ok(entries_for(image, arch, platform, options, &arrivals))
}

/// Of the places control arrived at, those that analysis does not find.
fn entries_for(
    image: &Image,
    arch: &dyn Architecture,
    platform: &dyn Platform,
    options: &Options,
    arrivals: &[CodeAddr],
) -> Vec<CodeAddr> {
    let mut options = Options { sweep: false, ..options.clone() };
    let mut entries = BTreeSet::new();
    for round in 1..=MAX_ROUNDS {
        progress::step(format_args!("analysing what was seen, round {round}"));
        let p = discover(arch, platform, image, &options);
        let leaders: HashSet<CodeAddr> = p.functions.values().flat_map(|f| f.blocks.keys().copied()).collect();
        let before = entries.len();
        entries.extend(arrivals.iter().filter(|a| !leaders.contains(a)));
        if entries.len() == before {
            break;
        }
        options.entries.extend(&entries);
    }
    entries.into_iter().collect()
}

/// A Super Nintendo program is all in its ROM, but running it shows what
/// cannot be told from there: the register widths it returns to from calls,
/// where computed jumps lead, and which mirrors of the ROM it runs in.
fn add_snes_code(
    image: &mut Image,
    arch: &dyn Architecture,
    platform: &dyn Platform,
    options: &Options,
    ram: &mut Ram,
) -> Result<Vec<CodeAddr>> {
    if options.observe == 0 {
        return Ok(vec![]);
    }
    trial_run(options);
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    let program = abi::Program { entry: image.entry.addr, functions: &[], data };
    let seen = snes_machine::observe(program, options.observe).map_err(|e| anyhow!(e))?;
    let in_ram = |a: &CodeAddr| matches!(a.addr >> 16, 0x7e | 0x7f) || a.addr & 0x40_0000 == 0 && a.addr & 0xffff < 0x2000;
    let (other, mut arrivals): (Vec<_>, Vec<_>) = seen.arrivals.into_iter().partition(in_ram);
    ram.copies = seen.ram;
    ram.arrivals = other;
    arrivals.retain(|a| lift_snes::add_mirror(image, a.addr));
    Ok(entries_for(image, arch, platform, options, &arrivals))
}

/// Where a 6502 program in ROM goes other than straight on.
#[derive(Default)]
struct Arrivals {
    at: BTreeSet<u64>,
    /// The address that follows the last instruction.
    next: Option<u16>,
    /// The last instruction returned from an interrupt, to anywhere.
    returned: bool,
}

struct SharedArrivals(Rc<RefCell<Arrivals>>);

impl Observer for SharedArrivals {
    fn step(&mut self, bus: &dyn Bus, at: u16, insn: &Lifted) {
        let a = &mut *self.0.borrow_mut();
        if !a.returned && a.next != Some(at) {
            a.at.insert(bus.resolve(at).into());
        }
        a.returned = bus.peek(at) == Some(0x40);
        // Where a jump or call leads counts, even if that is straight on.
        a.next = (insn.flow == Flow::Next).then(|| at.wrapping_add(insn.size as u16));
    }
    fn frame(&mut self, _: &dyn Bus) {}
}

/// A cartridge holds all of its program, but running it shows where computed
/// jumps lead that cannot be told from the code.
fn add_6502_code(
    image: &Image,
    arch: &dyn Architecture,
    platform: &dyn Platform,
    options: &Options,
) -> Result<Vec<CodeAddr>> {
    if options.observe == 0 {
        return Ok(vec![]);
    }
    trial_run(options);
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    let program = abi::Program { entry: image.entry.addr, functions: &[], data };
    let console = registry::console(&program.data).context("no runtime for this platform")?;
    let config = Config { frames: Some(options.observe), headless: true, mute: true, ..Config::default() };
    let host = Host::with_backend(config, Box::new(Explorer::default()));
    let mut machine = Machine::new(program, console, host).map_err(|e| anyhow!(e))?;
    let shared = Rc::new(RefCell::new(Arrivals::default()));
    machine.observer = Some(Box::new(SharedArrivals(shared.clone())));
    machine.run();
    drop(machine);
    // Code in RAM is left to the interpreter.
    let arrivals: Vec<CodeAddr> =
        shared.borrow().at.iter().filter(|&&a| image.is_executable(a)).map(|&a| CodeAddr::new(a, 0)).collect();
    Ok(entries_for(image, arch, platform, options, &arrivals))
}

/// A trial run of a cartridge that holds all of its program.
fn add_cartridge_code(
    image: &Image,
    arch: &dyn Architecture,
    platform: &dyn Platform,
    options: &Options,
    observe: fn(abi::Program, u64) -> Result<Vec<u64>, String>,
) -> Result<Vec<CodeAddr>> {
    if options.observe == 0 {
        return Ok(vec![]);
    }
    trial_run(options);
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    let program = abi::Program { entry: image.entry.addr, functions: &[], data };
    let arrivals = observe(program, options.observe).map_err(|e| anyhow!(e))?;
    // Code in RAM is left to the interpreter.
    let arrivals: Vec<CodeAddr> = arrivals
        .into_iter()
        .map(|a| CodeAddr::new(a, 0))
        .filter(|a| image.is_executable(a.addr))
        .collect();
    Ok(entries_for(image, arch, platform, options, &arrivals))
}

/// A Game Boy program is all in its cartridge, but puts routines in RAM.
fn add_game_boy_code(
    image: &Image,
    arch: &dyn Architecture,
    platform: &dyn Platform,
    options: &Options,
    ram: &mut Ram,
) -> Result<Vec<CodeAddr>> {
    if options.observe == 0 {
        return Ok(vec![]);
    }
    trial_run(options);
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    let program = abi::Program { entry: image.entry.addr, functions: &[], data };
    let (arrivals, stays) = gb_runtime::observe(program, options.observe).map_err(|e| anyhow!(e))?;
    let (other, rom): (Vec<CodeAddr>, Vec<CodeAddr>) =
        arrivals.into_iter().map(|a| CodeAddr::new(a, 0)).partition(|a| a.addr & 0xffff >= 0x8000);
    ram.copies = stays;
    ram.arrivals = other;
    let rom: Vec<CodeAddr> = rom.into_iter().filter(|a| image.is_executable(a.addr)).collect();
    Ok(entries_for(image, arch, platform, options, &rom))
}

/// What a trial run saw of code in RAM, for [`crate::overlays`] to find.
#[derive(Default)]
pub struct Ram {
    pub copies: Vec<gba_runtime::RamCode>,
    pub arrivals: Vec<CodeAddr>,
    /// The same in switched banks of the Mega Drive: the place, the bank in
    /// it, and where.
    pub banks: Vec<(usize, usize, Vec<CodeAddr>)>,
}

/// A Game Boy Advance program is all in its ROM, but copies some of it to RAM
/// and runs it there.
fn add_gba_code(
    image: &Image,
    arch: &dyn Architecture,
    platform: &dyn Platform,
    options: &Options,
    ram: &mut Ram,
) -> Result<Vec<CodeAddr>> {
    if options.observe == 0 {
        return Ok(vec![]);
    }
    trial_run(options);
    let data = image.segments.iter().map(|s| (s.addr, &*s.bytes.clone().leak())).collect();
    // The two instruction sets are told apart by the lowest bit.
    let program = abi::Program { entry: image.entry.addr | image.entry.mode as u64, functions: &[], data };
    let seen = gba_runtime::Gba::observe(program, options.observe).map_err(|e| anyhow!(e))?;
    let (rom, other): (Vec<CodeAddr>, Vec<CodeAddr>) = seen
        .arrivals
        .into_iter()
        .map(|a| CodeAddr::new(a & !1, (a & 1) as u8))
        .partition(|a| image.is_executable(a.addr));
    ram.copies = seen.ram;
    ram.arrivals = other;
    Ok(entries_for(image, arch, platform, options, &rom))
}

/// Run the program and add the code it loads to the image. Returns where that
/// begins, as far as analysis does not find out by itself.
pub fn add_code(
    image: &mut Image,
    arch: &dyn Architecture,
    platform: &dyn Platform,
    options: &Options,
    ram: &mut Ram,
) -> Result<Vec<CodeAddr>> {
    if image.platform == PlatformId::Gba {
        return add_gba_code(image, arch, platform, options, ram);
    }
    if image.platform == PlatformId::MegaDrive {
        return add_mega_drive_code(image, arch, platform, options, ram);
    }
    if image.platform == PlatformId::Snes {
        return add_snes_code(image, arch, platform, options, ram);
    }
    use PlatformId::{Atari2600, Atari5200, Atari7800, Nes, PcEngine};
    match image.platform {
        PlatformId::GameBoy => return add_game_boy_code(image, arch, platform, options, ram),
        PlatformId::MasterSystem => return add_cartridge_code(image, arch, platform, options, sms_runtime::observe),
        _ => {}
    }
    let layout = layout(image, options);
    if layout.is_none() && matches!(image.platform, Nes | Atari2600 | Atari5200 | Atari7800 | PcEngine) {
        return add_6502_code(image, arch, platform, options);
    }
    let Some(layout) = layout.filter(|_| options.observe > 0) else { return Ok(vec![]) };
    trial_run(options);
    let Watch { mut copies, last, .. } = watch(image, layout, options)?;
    if copies.is_empty() {
        return Ok(vec![]);
    }
    // A program may jump to what it has loaded since the copy was taken. What
    // was there before is not the code it means.
    let replaced: Vec<Vec<u16>> = copies
        .iter()
        .map(|c| {
            let others: Vec<&Copy> = copies.iter().filter(|o| (o.bank, o.base) == (c.bank, c.base)).collect();
            let other = |a: usize| others.iter().any(|o| o.code[a] && o.memory[a] != c.memory[a]);
            c.addresses().filter(|&a| !c.is_code(a) && other(c.at(a))).collect()
        })
        .collect();
    for (c, replaced) in copies.iter_mut().zip(replaced) {
        c.volatile.extend(replaced);
        // The zero page and the stack are never a good place to look.
        let low = layout.zero_page..layout.zero_page + 0x200;
        let changes = last.get(&c.bank).map(|l| &l.1);
        let restless = |a: &u16| low.contains(a) || changes.is_some_and(|n| n[c.at(*a)] >= RESTLESS);
        let moving: Vec<u16> = c.addresses().filter(|a| !c.is_code(*a) && restless(a)).collect();
        c.volatile.extend(moving);
        let used = |a: &usize| c.memory[*a] != 0 || c.code[*a];
        let mut all = 0..layout.size;
        let first = all.find(used).unwrap_or(0);
        let last = all.rfind(used).unwrap_or(first);
        image.segments.push(Segment {
            name: format!("code{}", c.image),
            addr: c.image_address(c.base + first as u16),
            bytes: c.memory[first..=last].to_vec(),
            executable: true,
            read_only: false,
        });
    }
    if image.platform == PlatformId::Lynx {
        // It is in the first copy.
        image.entry = CodeAddr::new(copies[0].image_address(image.entry.addr as u16), 0);
    }
    let by_image: HashMap<u64, usize> = copies.iter().enumerate().map(|(n, c)| (c.image as u64, n)).collect();

    let mut options = Options { sweep: false, ..options.clone() };
    let mut entries = BTreeSet::new();
    let mut ends = vec![];
    // Operand bytes that lifted code reads when it runs.
    let mut operands = vec![];
    // Where jumps went, with the size of the jump and the opcodes at both ends.
    // Copies often differ only in operands, and the runtime may use any of them,
    // so each needs what was seen in all, even one that never ran the jump.
    let seen: BTreeSet<(u16, u16, u8, u8, u8)> = copies
        .iter()
        .flat_map(|c| {
            // Those to another bank need no help: that is where it is entered.
            let place = |&(from, to): &(u16, u16)| Some((from, to, c.sizes[&from], c.byte(from)?, c.byte(to)?));
            c.targets.iter().filter_map(place)
        })
        .collect();
    for round in 1..=MAX_ROUNDS {
        progress::step(format_args!("analysing loaded code, round {round}"));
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
        operands = insns().flat_map(|i| i.at.addr + 1..i.next().addr).filter(|&a| image.is_volatile(a, 1)).collect();

        let mut more = false;
        for i in insns() {
            for s in &i.body {
                // Not every change may have happened while we watched.
                if let Stmt::Store { addr: Val::Const(a @ 0..=0xffff, _), .. } = s {
                    // Most likely in the same bank. Otherwise it could be any.
                    let a = *a as u16;
                    let own = by_image.get(&(i.at.addr >> 16)).copied().filter(|n| copies[*n].byte(a).is_some());
                    for (n, c) in copies.iter_mut().enumerate() {
                        let meant = own.map_or(c.byte(a).is_some(), |own| n == own);
                        if meant && lifted.contains(&c.image_address(a)) {
                            more |= c.volatile.insert(a);
                        }
                    }
                }
            }
        }
        for c in &copies {
            let known = |a: u16| starts.contains(&c.image_address(a));
            let excluded = |a: u16| c.volatile.contains(&a);
            let mut follows = None;
            for (&a, &size) in &c.sizes {
                let missing = !known(a) && !excluded(a);
                // Where code that was not found begins, and where the program
                // jumps to that which was.
                if missing && follows != Some(a)
                    || c.arrivals.contains(&a) && !excluded(a) && !leaders.contains(&c.image_address(a))
                {
                    more |= entries.insert(CodeAddr::new(c.image_address(a), 0));
                }
                follows = missing.then(|| a.wrapping_add(size as u16));
            }
            // Lifted code does not know where a jump with a changing target
            // goes, so it can only go to what has an entry.
            for &(from, to, size, opcode, first) in &seen {
                let same = known(from) && c.byte(from) == Some(opcode) && c.byte(to) == Some(first);
                let changes = bytes(from, size).skip(1).any(|a| c.volatile.contains(&a));
                if same && changes && !excluded(to) {
                    more |= entries.insert(CodeAddr::new(c.image_address(to), 0));
                }
            }
        }
        if !more {
            break;
        }
        options.entries.extend(&entries);
    }

    // Tell the runtime where lifted code ends, and which operands it reads.
    let at_end = ends.iter().flat_map(|end| *end..end + 3).filter(|a| image.is_volatile(*a, 1));
    let list: BTreeSet<u64> = at_end.chain(operands).collect();
    if !list.is_empty() {
        image.segments.push(Segment {
            name: "patched".into(),
            addr: layout.patched,
            bytes: list.iter().flat_map(|a| (*a as u32).to_le_bytes()).collect(),
            executable: false,
            read_only: true,
        });
    }
    Ok(entries.into_iter().collect())
}
