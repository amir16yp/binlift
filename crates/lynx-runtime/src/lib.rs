//! Atari Lynx for recompiled cartridges.
//!
//! Implemented: the sprite engine with scaling, tilting and collisions,
//! arithmetic, all timers, the display, sound in stereo, reading cartridges,
//! pictures that need the console to be turned, all kinds of cartridges with
//! their memory for saved games, and the serial port, if several consoles run
//! at once.
//!
//! Where code comes from is explained in [`lift_lynx`]. The firmware is not
//! needed.

mod cart;
mod eeprom;
mod memory;
mod mikey;
mod suzy;
mod uart;

use cart::Cart;
use lift_lynx::{Cartridge, Rotation, FILE, PATCHED};
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Controller, Frame, Inputs};
use memory::Memory;
use mikey::{Mikey, CLOCK, FRAME};
use mos6502_machine::{collect, Bus, Cable, Console, Data, WDC65SC02};
use suzy::{Suzy, HEIGHT, WIDTH};

const LEVEL: Console = Console {
    controller: Controller {
        id: "lynx",
        name: "Atari Lynx",
        players: {
            use Button::*;
            // L and R are the option buttons, and Start is Pause.
            &[&[Up, Down, Left, Right, A, B, L, R, Start]]
        },
    },
    width: WIDTH as usize,
    height: HEIGHT as usize,
    fps: CLOCK as f64 / FRAME as f64,
    insert: |data, setup| Ok(Box::new(Lynx::new(data, setup.saved)?)),
    extras: &[],
    cpu: &WDC65SC02,
};

pub static CONSOLE: Console = LEVEL;
/// Held upright.
pub static TURNED: Console = Console { width: LEVEL.height, height: LEVEL.width, ..LEVEL };

fn cartridge(data: &Data) -> Option<Cartridge> {
    let file = collect(data, |a| (FILE..PATCHED).contains(&a).then(|| (a - FILE) as usize));
    Cartridge::parse(&file).ok()
}

fn rotation(cart: &Cartridge) -> Rotation {
    match cart {
        Cartridge::Rom { rotation, .. } => *rotation,
        Cartridge::Program { .. } => Rotation::None,
    }
}

/// The console if the program is for the Lynx.
pub fn console(data: &Data) -> Option<&'static Console> {
    let turned = rotation(&cartridge(data)?) != Rotation::None;
    Some(if turned { &TURNED } else { &CONSOLE })
}

/// The part of the firmware that programs use: a routine that selects the page
/// of the cartridge given in A. Ours leaves the work to a register that the
/// real console does not have.
const FIRMWARE: [u8; 4] = [0x8d, SELECT_PAGE, 0xfd, 0x60];
const SELECT_PAGE: u8 = 0x97;

/// Ticks that an access to data takes longer than one to code, and an access to
/// Suzy longer than that.
const DATA_COST: u32 = 2;
const SUZY_COST: u32 = 7;

struct Lynx {
    memory: Memory,
    mikey: Mikey,
    suzy: Suzy,
    /// Hides devices and firmware, so that there is memory instead.
    map: u8,
    rotation: Rotation,
    /// When Suzy is done with its sprites.
    drawn: u64,
    asleep: bool,
    stall: u32,
}

/// What an address belongs to.
enum Place {
    Ram,
    Suzy,
    Mikey,
    Firmware,
    Map,
}

impl Lynx {
    fn new(data: &Data, saved: Option<Vec<u8>>) -> Result<Lynx, String> {
        let cart = cartridge(data).ok_or("no Lynx cartridge")?;
        let boot = cart.boot()?;
        let rotation = rotation(&cart);
        let mut memory = Memory::new(data);
        let start = boot.address as usize;
        memory.bytes[start..start + boot.bytes.len()].copy_from_slice(&boot.bytes);
        Ok(Lynx {
            memory,
            mikey: Mikey::new(rotation),
            suzy: Suzy::new(Cart::new(cart, &boot, saved)),
            map: 0,
            rotation,
            drawn: 0,
            asleep: false,
            stall: 0,
        })
    }

    fn place(&self, a: u16) -> Place {
        let (hidden, place) = match a {
            0xfc00..=0xfcff => (1, Place::Suzy),
            0xfd00..=0xfdff => (2, Place::Mikey),
            0xfe00..=0xfff7 => (4, Place::Firmware),
            0xfff9 => (0, Place::Map),
            0xfffa.. => (8, Place::Firmware),
            _ => return Place::Ram,
        };
        if self.map & hidden != 0 {
            Place::Ram
        } else {
            place
        }
    }

    fn firmware(a: u16) -> u8 {
        FIRMWARE.get(a as usize - 0xfe00).copied().unwrap_or(0xff)
    }
}

impl Bus for Lynx {
    fn read(&mut self, a: u16, now: u64) -> u8 {
        self.stall += DATA_COST;
        match self.place(a) {
            Place::Ram => self.memory.bytes[a as usize],
            Place::Firmware => Self::firmware(a),
            Place::Map => self.map,
            Place::Suzy => {
                self.stall += SUZY_COST;
                let v = self.suzy.read(a as u8);
                if a as u8 == 0x92 {
                    v | (now < self.drawn) as u8
                } else {
                    v
                }
            }
            Place::Mikey => {
                self.mikey.sync(now, &self.memory);
                let v = self.mikey.read(a as u8, now);
                match self.suzy.cart.line().filter(|_| a as u8 == 0x8b && self.mikey.io_direction & 0x10 == 0) {
                    Some(line) => v & !0x10 | (line as u8) << 4,
                    None => v,
                }
            }
        }
    }

    fn write(&mut self, a: u16, v: u8, now: u64) {
        self.stall += DATA_COST;
        match self.place(a) {
            Place::Ram => self.memory.write(a, v),
            Place::Firmware => {}
            Place::Map => {
                self.map = v;
                self.memory.overlays.changed = true;
            }
            Place::Suzy => self.suzy.write(a as u8, v),
            Place::Mikey => {
                self.mikey.sync(now, &self.memory);
                self.mikey.write(a as u8, v, now);
                match a as u8 {
                    0x87 => self.suzy.cart.strobe(v & 1 != 0, self.mikey.io_data & 2 != 0),
                    0x91 => {
                        if self.suzy.go {
                            self.drawn = now + self.suzy.draw(&mut self.memory) as u64;
                        }
                        self.asleep = now < self.drawn && !self.irq();
                    }
                    SELECT_PAGE => self.suzy.cart.select_page(v),
                    0x8a | 0x8b => {
                        let (data, direction) = (self.mikey.io_data, self.mikey.io_direction);
                        self.suzy.cart.set_line(data & 0x10 != 0, direction & 0x10 != 0);
                    }
                    _ => {}
                }
            }
        }
    }

    fn clocks_per_cycle(&self) -> u32 {
        4
    }

    fn peek(&self, a: u16) -> Option<u8> {
        match self.place(a) {
            Place::Ram => Some(self.memory.bytes[a as usize]),
            Place::Firmware => Some(Self::firmware(a)),
            Place::Map => Some(self.map),
            _ => None,
        }
    }

    fn resolve(&self, a: u16) -> u32 {
        let bank = if matches!(self.place(a), Place::Ram) { self.memory.bank(a) } else { 0 };
        bank << 16 | a as u32
    }

    fn sync(&mut self, now: u64) {
        self.mikey.sync(now, &self.memory);
        self.asleep &= now < self.drawn && !self.irq();
        self.memory.overlays.changed = false;
    }

    fn next_event(&self) -> u64 {
        if self.memory.overlays.changed {
            // Lifted code has to find out before it goes on.
            return 0;
        }
        self.mikey.next_event.min(if self.asleep { self.drawn } else { u64::MAX })
    }

    fn take_stall(&mut self) -> u32 {
        std::mem::take(&mut self.stall) + std::mem::take(&mut self.mikey.stall)
    }
    fn take_nmi(&mut self) -> bool {
        false
    }
    fn irq(&self) -> bool {
        self.mikey.pending() != 0
    }
    fn asleep(&self) -> bool {
        self.asleep
    }
    fn set_lifted(&mut self, starts: &[u32]) {
        self.memory.set_lifted(starts);
    }

    fn save_data(&self) -> Option<&[u8]> {
        self.suzy.cart.eeprom.as_ref().filter(|e| e.written).map(|e| &*e.bytes)
    }
    fn plug_in(&mut self, cable: Cable) -> Result<(), Cable> {
        self.mikey.plug_in(cable);
        Ok(())
    }

    fn take_frame(&mut self) -> Option<Frame<'_>> {
        let (width, height) = match self.rotation {
            Rotation::None => (WIDTH, HEIGHT),
            _ => (HEIGHT, WIDTH),
        };
        let done = std::mem::take(&mut self.mikey.frame_done);
        done.then_some(Frame { width: width as usize, height: height as usize, pixels: &self.mikey.pixels })
    }

    fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.mikey.take_sound(now, out);
    }

    fn set_input(&mut self, inputs: &Inputs) {
        use Button::*;
        // The console is turned, so its directions are, too.
        let [up, down, left, right] = match self.rotation {
            Rotation::None => [Up, Down, Left, Right],
            Rotation::Left => [Left, Right, Down, Up],
            Rotation::Right => [Right, Left, Up, Down],
        };
        let buttons = [A, B, R, L, right, left, down, up];
        let held = |b: Button| inputs[0].held(b);
        self.suzy.buttons = buttons.iter().enumerate().fold(0, |v, (n, b)| v | (held(*b) as u8) << n);
        self.suzy.pause = held(Start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lift_runtime::Input;

    fn lynx() -> Lynx {
        Lynx::new(&[(FILE, b"\x80\x08\x04\x00\x00\x0eBS93\xea\xea")], None).unwrap()
    }

    #[test]
    fn memory_behind_devices() {
        let mut c = lynx();
        assert_eq!((c.memory.bytes[0x400], c.peek(0xfc00), c.read(0xfd88, 0)), (0xea, None, 1));
        c.write(0xfff9, 0x0b, 0);
        assert_eq!(c.next_event(), 0, "what the CPU runs may have changed");
        for a in [0xfc00, 0xfd88, 0xfe00, 0xfffe] {
            c.write(a, 0x55, 0);
        }
        assert_eq!([0xfc00, 0xfd88, 0xfe00, 0xfffe, 0xfff9].map(|a| c.read(a, 0)), [0x55, 0x55, 0x8d, 0x55, 0x0b]);
    }

    #[test]
    fn buttons_of_a_turned_console() {
        let mut c = lynx();
        let mut inputs = Inputs::default();
        let mut input = Input::default();
        for b in [Button::Up, Button::A, Button::L, Button::Start] {
            input.press(b);
        }
        inputs[0] = input;
        for (rotation, buttons) in [(Rotation::None, 0x89), (Rotation::Left, 0x19), (Rotation::Right, 0x29)] {
            c.rotation = rotation;
            c.set_input(&inputs);
            assert_eq!((c.read(0xfcb0, 0), c.read(0xfcb1, 0)), (buttons, 1), "{rotation:?}");
        }
    }

    #[test]
    fn sleeps_until_sprites_are_drawn() {
        let mut c = lynx();
        // One sprite that is skipped.
        for (a, v) in [(0x1001, 4), (0xfc10, 0), (0xfc11, 0x10), (0xfc91, 1), (0xfd91, 0)] {
            c.write(a, v, 1000);
        }
        assert!(c.asleep() && c.drawn > 1000 && c.next_event() == c.drawn);
        assert_eq!(c.read(0xfc92, 1000) & 1, 1);
        c.sync(c.drawn);
        assert!(!c.asleep());
    }
}
