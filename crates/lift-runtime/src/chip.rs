//! Recompiling the processors on cartridges ahead of time, and running what
//! was recompiled.
//!
//! Their code is in ROM, which never changes, so a block is known by where it
//! begins in the ROM. Each instruction of a block becomes a call of the
//! runtime's code for its kind, with the instruction as a constant. Code is
//! only looked for where something leads: where a trial run entered it, and
//! where its own jumps go. The rest is left to the interpreter.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::c_void;
use std::fmt::Write;
use std::sync::Mutex;

/// One instruction, as recompiled code calls it: the chip, what it reaches,
/// and the instruction. True if execution does not simply go on.
pub type Step = unsafe extern "C" fn(*mut c_void, *const c_void, u32) -> bool;
/// A recompiled block from its `first` instruction on, for at most `left` of
/// them, which returns how many it ran.
type Function = unsafe extern "C" fn(*mut c_void, *const c_void, u32, u32) -> u32;

/// A place in a block, as the generated code lists it.
#[repr(C)]
pub struct Block {
    offset: u32,
    first: u32,
    run: Function,
}

/// The lists of the program that this runtime is linked into.
static REGISTERED: Mutex<Vec<(u32, usize, usize)>> = Mutex::new(Vec::new());

/// Called by the generated code before the program starts.
///
/// # Safety
/// `blocks` must point to `count` blocks that live as long as the program.
#[no_mangle]
pub unsafe extern "C" fn blrt_chip_register(kind: u32, blocks: *const Block, count: u64) {
    REGISTERED.lock().expect("registering").push((kind, blocks as usize, count as usize));
}

/// A processor whose code can be recompiled.
pub trait Chip: Clone + PartialEq {
    /// What it reaches that it cannot change.
    type Env;
    /// Tells the blocks of different chips apart.
    const KIND: u32;
    const NAME: &'static str;

    fn running(&self) -> bool;
    /// Where in its ROM the next instruction is, if it is in ROM.
    fn position(&self, env: &Self::Env) -> Option<usize>;
    /// Interpret one instruction.
    fn step(&mut self, env: &Self::Env);
    /// Whether it arrived here other than from the instruction before.
    fn landed(&self) -> bool;
}

/// The recompiled code of one chip.
#[derive(Default)]
pub struct Native {
    blocks: HashMap<usize, (u32, Function)>,
    /// Instructions run recompiled, and interpreted.
    pub ran: [u64; 2],
    /// Set on a trial run: where interpreted execution landed.
    pub seen: Option<BTreeSet<usize>>,
    /// Whether to run the interpreter alongside, and compare.
    check: bool,
}

impl Native {
    pub fn new<C: Chip>() -> Native {
        let mut blocks = HashMap::new();
        for &(kind, list, count) in REGISTERED.lock().expect("registered").iter() {
            if kind == C::KIND {
                // SAFETY: as `blrt_chip_register` requires.
                let list = unsafe { std::slice::from_raw_parts(list as *const Block, count) };
                blocks.extend(list.iter().map(|b| (b.offset as usize, (b.first, b.run))));
            }
        }
        Native { blocks, ran: [0; 2], seen: None, check: std::env::var_os("LIFT_CHIP_CHECK").is_some() }
    }

    /// Run the chip for `count` instructions. A block stops where they end, so
    /// that nothing happens sooner than it would interpreted.
    pub fn run<C: Chip>(&mut self, chip: &mut C, env: &C::Env, count: u64) {
        let mut left = count;
        while left > 0 && chip.running() {
            let at = chip.position(env);
            if let Some(&(first, run)) = at.and_then(|at| self.blocks.get(&at)) {
                let checked = self.check.then(|| chip.clone());
                let limit = left.min(u32::MAX.into()) as u32;
                let (c, e) = (chip as *mut C as *mut c_void, env as *const C::Env as *const c_void);
                // SAFETY: the code was generated for these types.
                let ran = u64::from(unsafe { run(c, e, first, limit) });
                if let Some(mut other) = checked {
                    for _ in 0..ran {
                        other.step(env);
                    }
                    if other != *chip {
                        eprintln!("{} MISMATCH in the {ran} instructions at {:#08x}", C::NAME, at.unwrap_or(0));
                        *chip = other;
                    }
                }
                self.ran[0] += ran;
                left -= ran;
            } else {
                if let (Some(seen), Some(at), true) = (&mut self.seen, at, chip.landed()) {
                    seen.insert(at);
                }
                chip.step(env);
                self.ran[1] += 1;
                left -= 1;
            }
        }
    }
}

/// A block as a chip's decoder finds it.
pub struct Code {
    /// Each instruction with its kind, the index into the step table, and its
    /// place in ROM.
    pub instructions: Vec<(u32, u32, usize)>,
    /// The places in ROM that it leads to, as far as can be told.
    pub next: Vec<usize>,
}

/// The LLVM IR for the code that begins at `seen` and what it leads to, or
/// `None` if there is none. `steps` names the runtime's table of [`Step`]s.
pub fn recompile<C: Chip>(steps: &str, kinds: usize, seen: &BTreeSet<usize>, decode: impl Fn(usize) -> Code) -> Option<String> {
    let mut work = seen.clone();
    let mut done = BTreeSet::new();
    let mut out = format!(
        "; The {}'s code, recompiled.\n\
         @{steps} = external global [{kinds} x ptr]\n\
         declare void @blrt_chip_register(i32, ptr, i64)\n",
        C::NAME
    );
    // Each place that can be entered: its block, and which instruction of it.
    let mut list = BTreeMap::new();
    while let Some(start) = work.pop_first() {
        if !done.insert(start) {
            continue;
        }
        let code = decode(start);
        if code.instructions.is_empty() {
            continue;
        }
        work.extend(code.next.iter().filter(|n| !done.contains(n)));
        _ = writeln!(out, "define internal i32 @x{start}(ptr %c, ptr %env, i32 %first, i32 %left) {{");
        _ = writeln!(out, "  %stop = add i32 %first, %left");
        let cases: String = (1..code.instructions.len()).map(|n| format!(" i32 {n}, label %c{n}")).collect();
        _ = writeln!(out, "  switch i32 %first, label %c0 [{cases} ]");
        for (n, &(kind, word, at)) in code.instructions.iter().enumerate() {
            list.entry(at).and_modify(|e| if n == 0 { *e = (start, n) }).or_insert((start, n));
            _ = writeln!(out, "c{n}:");
            _ = writeln!(out, "  %a{n} = getelementptr ptr, ptr @{steps}, i64 {kind}");
            _ = writeln!(out, "  %f{n} = load ptr, ptr %a{n}");
            _ = writeln!(out, "  %j{n} = call zeroext i1 %f{n}(ptr %c, ptr %env, i32 {word})");
            let count = n + 1;
            _ = writeln!(out, "  %d{n} = sub i32 {count}, %first");
            if count == code.instructions.len() {
                _ = writeln!(out, "  ret i32 %d{n}");
            } else {
                _ = writeln!(out, "  %e{n} = icmp eq i32 %stop, {count}\n  %x{n} = or i1 %e{n}, %j{n}");
                _ = writeln!(out, "  br i1 %x{n}, label %r{n}, label %c{count}\nr{n}:\n  ret i32 %d{n}");
            }
        }
        out.push_str("}\n");
    }
    let count = list.len();
    if count == 0 {
        return None;
    }
    let list: Vec<String> = list
        .iter()
        .map(|(at, (start, first))| format!("{{ i32, i32, ptr }} {{ i32 {at}, i32 {first}, ptr @x{start} }}"))
        .collect();
    _ = writeln!(out, "@blocks = internal constant [{count} x {{ i32, i32, ptr }}] [{}]", list.join(", "));
    _ = writeln!(
        out,
        "define internal void @register_blocks() {{\n  call void @blrt_chip_register(i32 {}, ptr @blocks, i64 {count})\n  ret void\n}}",
        C::KIND
    );
    out.push_str("@llvm.global_ctors = appending global [1 x { i32, ptr, ptr }] [{ i32, ptr, ptr } { i32 65535, ptr @register_blocks, ptr null }]\n");
    Some(out)
}
