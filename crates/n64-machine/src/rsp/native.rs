//! Running the recompiled microcode: which of its runs is in instruction
//! memory where the processor is.

use super::recompile::length;
use super::{Rsp, SpMemory};
use std::collections::HashMap;
use std::sync::Mutex;

type Function = unsafe extern "C" fn(*mut Rsp, *mut u8, u32);

/// A run, as the generated code lists it.
#[repr(C)]
pub struct Run {
    words: *const u8,
    count: u32,
    run: Function,
}

type Vector = unsafe extern "C" fn(*mut Rsp, u32);
type Transfer = unsafe extern "C" fn(*mut Rsp, *mut SpMemory, u32);

/// # Safety
/// `s` must point to the processor.
unsafe extern "C" fn vector<const FUNCT: u32>(s: *mut Rsp, word: u32) {
    // The operation is known here, so only its own code is left.
    (*s).vector(word & !63 | FUNCT);
}

/// # Safety
/// `s` and `m` must point to the processor and its memory.
unsafe extern "C" fn load<const KIND: u32>(s: *mut Rsp, m: *mut SpMemory, word: u32) {
    (*s).load(word & !(31 << 11) | KIND << 11, &*m);
}

/// # Safety
/// As [`load`].
unsafe extern "C" fn store<const KIND: u32>(s: *mut Rsp, m: *mut SpMemory, word: u32) {
    (*s).store(word & !(31 << 11) | KIND << 11, &mut *m);
}

macro_rules! table {
    ($f:ident; $($n:literal)*) => { [$($f::<$n> as _),*] };
}

/// The vector operations, for the generated code to call.
#[no_mangle]
pub static blrt_rsp_vector: [Vector; 64] = table!(vector;
    0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31
    32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63);
/// The kinds of vector loads.
#[no_mangle]
pub static blrt_rsp_load: [Transfer; 32] = table!(load;
    0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31);
/// And stores.
#[no_mangle]
pub static blrt_rsp_store: [Transfer; 32] = table!(store;
    0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31);

/// Moves between the registers of the two units.
///
/// # Safety
/// `s` must point to the processor.
#[no_mangle]
pub unsafe extern "C" fn blrt_rsp_move(s: *mut Rsp, word: u32) {
    (*s).coprocessor(word);
}

/// Read `size` bytes of data memory, most significant first.
///
/// # Safety
/// `m` must point to the processor's memory.
#[no_mangle]
pub unsafe extern "C" fn blrt_rsp_read(m: *const SpMemory, address: u32, size: u32, signed: u32) -> u32 {
    let v = (0..size).fold(0, |v, n| v << 8 | u32::from((*m)[(address.wrapping_add(n) & 0xfff) as usize]));
    match (signed != 0, size) {
        (true, 1) => v as u8 as i8 as u32,
        (true, 2) => v as u16 as i16 as u32,
        _ => v,
    }
}

/// # Safety
/// As [`blrt_rsp_read`].
#[no_mangle]
pub unsafe extern "C" fn blrt_rsp_write(m: *mut SpMemory, address: u32, size: u32, value: u32) {
    for n in 0..size {
        (&mut *m)[(address.wrapping_add(n) & 0xfff) as usize] = (value >> (8 * (size - 1 - n))) as u8;
    }
}

/// The lists of the program that this runtime is linked into.
static REGISTERED: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

/// Called by the generated code before the program starts.
///
/// # Safety
/// `runs` must point to `count` runs that live as long as the program.
#[no_mangle]
pub unsafe extern "C" fn blrt_rsp_register(runs: *const Run, count: usize) {
    REGISTERED.lock().expect("registering").push((runs as usize, count));
}

/// Where to enter which function.
#[derive(Clone, Copy)]
struct Entry {
    run: Function,
    at: u32,
    count: u32,
}

#[derive(Default)]
pub struct Native {
    /// By the instructions from an entry to the end of its run.
    entries: HashMap<&'static [u8], Entry>,
    /// What was last found at each address, with the instructions it was for.
    found: Vec<(Vec<u8>, Option<Entry>)>,
    /// Whether to run the interpreter alongside, and compare.
    check: bool,
}

impl Native {
    pub fn new() -> Native {
        let mut entries = HashMap::new();
        for &(runs, count) in REGISTERED.lock().expect("registered").iter() {
            // SAFETY: as `blrt_rsp_register` requires.
            let runs = unsafe { std::slice::from_raw_parts(runs as *const Run, count) };
            for r in runs {
                // SAFETY: a run has `count` words.
                let words: &'static [u8] = unsafe { std::slice::from_raw_parts(r.words, 4 * r.count as usize) };
                for at in 0..r.count {
                    let rest = &words[4 * at as usize..];
                    // Not the delay slot of the run's jump, which does not end there.
                    if length(to_words(rest)) == rest.len() / 4 {
                        entries.entry(rest).or_insert(Entry { run: r.run, at, count: r.count - at });
                    }
                }
            }
        }
        let check = std::env::var_os("LIFT_RSP_CHECK").is_some();
        Native { entries, found: vec![(vec![], None); 0x400], check }
    }

    /// Run the recompiled code at the processor's address, and return how many
    /// instructions that was; `None` if there is none for it.
    pub fn run(&mut self, rsp: &mut Rsp, m: &mut SpMemory) -> Option<u64> {
        if self.entries.is_empty() || rsp.next != (rsp.pc + 4) & 0xffc {
            return None;
        }
        let at = 0x1000 + rsp.pc as usize;
        let slot = &mut self.found[rsp.pc as usize / 4];
        let known = !slot.0.is_empty() && m[at..].starts_with(&slot.0);
        if !known {
            let len = length(to_words(&m[at..0x2000]));
            // What stops a run is remembered as its own word.
            let code = &m[at..at + 4 * len.max(1)];
            *slot = (code.to_vec(), self.entries.get(code).copied().filter(|_| len > 0));
        }
        let entry = slot.1?;
        let checked = self.check.then(|| (rsp.clone(), *m));
        // SAFETY: the code was generated for this processor, and only reaches
        // into the first half of the memory.
        unsafe { (entry.run)(rsp, m.as_mut_ptr(), entry.at) };
        if let Some((mut other, mut memory)) = checked {
            for _ in 0..entry.count {
                other.step(&mut memory);
            }
            if other != *rsp || memory != *m {
                eprintln!("RSP MISMATCH in the run of {} at entry {}: {:02x?}", entry.count, entry.at, &memory[at..at + 4 * entry.count as usize]);
                (*rsp, *m) = (other, memory);
            }
        }
        Some(entry.count as u64)
    }
}

fn to_words(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    bytes.chunks_exact(4).map(|w| u32::from_be_bytes(w.try_into().expect("four bytes")))
}
