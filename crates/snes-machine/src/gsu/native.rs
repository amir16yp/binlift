//! Running the recompiled Super FX code.

use super::{Cart, Gsu};
use std::collections::HashMap;
use std::sync::Mutex;

type Step = unsafe extern "C" fn(*mut Gsu, *mut Cart) -> bool;
/// A block from its `first` instruction on, until the processor's time is up:
/// how many it ran.
type Function = unsafe extern "C" fn(*mut Gsu, *mut Cart, u32) -> u32;

/// A place in a block, as the generated code lists it.
#[repr(C)]
pub struct Block {
    offset: u32,
    first: u32,
    run: Function,
}

/// The lists of the program that this runtime is linked into.
static REGISTERED: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

/// Called by the generated code before the program starts.
///
/// # Safety
/// `blocks` must point to `count` blocks that live as long as the program.
#[no_mangle]
pub unsafe extern "C" fn blrt_gsu_register(blocks: *const Block, count: u64) {
    REGISTERED.lock().expect("registering").push((blocks as usize, count as usize));
}

/// # Safety
/// `g` and `cart` must point to the processor and what it reaches.
unsafe extern "C" fn step<const OPCODE: u8>(g: *mut Gsu, cart: *mut Cart) -> bool {
    (*g).step_known::<OPCODE>(&mut *cart)
}

macro_rules! row {
    ($h:literal) => {
        [
            step::<{ $h }>, step::<{ $h + 1 }>, step::<{ $h + 2 }>, step::<{ $h + 3 }>,
            step::<{ $h + 4 }>, step::<{ $h + 5 }>, step::<{ $h + 6 }>, step::<{ $h + 7 }>,
            step::<{ $h + 8 }>, step::<{ $h + 9 }>, step::<{ $h + 10 }>, step::<{ $h + 11 }>,
            step::<{ $h + 12 }>, step::<{ $h + 13 }>, step::<{ $h + 14 }>, step::<{ $h + 15 }>,
        ]
    };
}

/// The code of each instruction, for the generated code to call.
#[no_mangle]
pub static blrt_gsu_steps: [[Step; 16]; 16] = [
    row!(0x00), row!(0x10), row!(0x20), row!(0x30), row!(0x40), row!(0x50), row!(0x60), row!(0x70),
    row!(0x80), row!(0x90), row!(0xa0), row!(0xb0), row!(0xc0), row!(0xd0), row!(0xe0), row!(0xf0),
];

#[derive(Default)]
pub struct Native {
    blocks: HashMap<usize, (u32, Function)>,
    /// Instructions run recompiled, and interpreted.
    pub ran: [u64; 2],
    /// Whether to run the interpreter alongside, and compare.
    check: bool,
}

impl Native {
    pub fn new() -> Native {
        let mut blocks = HashMap::new();
        for &(list, count) in REGISTERED.lock().expect("registered").iter() {
            // SAFETY: as `blrt_gsu_register` requires.
            let list = unsafe { std::slice::from_raw_parts(list as *const Block, count) };
            blocks.extend(list.iter().map(|b| (b.offset as usize, (b.first, b.run))));
        }
        let check = std::env::var_os("LIFT_GSU_CHECK").is_some();
        Native { blocks, ran: [0; 2], check }
    }

    /// Run the processor for `clocks`. A block stops where they end, so that
    /// nothing happens sooner than it would interpreted.
    pub fn run(&mut self, gsu: &mut Gsu, cart: &mut Cart, clocks: u64) {
        gsu.left += clocks as i64;
        while gsu.left > 0 && gsu.running() {
            // Only the console can end this wait, and it cannot start within a
            // block.
            if gsu.held_up() {
                break;
            }
            let block = gsu.position(cart.rom.len()).and_then(|at| self.blocks.get(&at).copied());
            if let (Some((first, run)), 0x18) = (block, gsu.scmr & 0x18) {
                let checked = self.check.then(|| (gsu.clone(), cart.ram.to_vec()));
                // SAFETY: the code was generated for these.
                let ran = u64::from(unsafe { run(gsu, cart, first) });
                if let Some((other, ram)) = checked {
                    compare(other, ram, ran, gsu, cart);
                }
                self.ran[0] += ran;
            } else {
                if gsu.landed {
                    let at = gsu.position(cart.rom.len());
                    if let (Some(seen), Some(at)) = (&mut gsu.arrivals, at) {
                        seen.insert(at);
                    }
                }
                gsu.step(cart);
                self.ran[1] += 1;
            }
        }
        // Time spent waiting or stopped is gone; time owed stays owed.
        gsu.left = gsu.left.min(0);
    }
}

/// Interpret what a block has just run, and keep the interpreter's result if
/// they differ.
fn compare(mut other: Gsu, mut ram: Vec<u8>, count: u64, gsu: &mut Gsu, cart: &mut Cart) {
    let start = other.r[15];
    let mut alongside = Cart { rom: cart.rom, ram: &mut ram };
    for _ in 0..count {
        other.step(&mut alongside);
    }
    if other != *gsu || ram != cart.ram {
        lift_runtime::report!("Super FX MISMATCH in the {count} instructions before {start:#06x}");
        *gsu = other;
        cart.ram.copy_from_slice(&ram);
    }
}
