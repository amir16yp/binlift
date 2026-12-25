//! PC Engine and TurboGrafx-16 for recompiled HuCards.
//!
//! Implemented: the video chip with all its interrupts and copies, all of the
//! sound generator, the timer, memory mapping, and controllers on a
//! multitap. Not implemented: CD-ROM, the SuperGrafx, six-button controllers,
//! memory for saved games, and changes to the picture within a line.

mod sound;
mod video;

use lift_pce::{Card, BANK, HEADER, OTHER_BANKS};
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Controller, Frame, Input, Inputs, MAX_PLAYERS};
use mos6502_machine::{collect, Bus, Console, Data, HUC6280, PORT_MAP, PORT_SPEED};
use sound::Sound;
use video::{Video, HEIGHT, LINE, WIDTH};

pub static CONSOLE: Console = Console {
    controller: Controller {
        id: "pcengine",
        name: "PC Engine / TurboGrafx-16",
        players: {
            use Button::*;
            const EACH: &[Button] = &[Up, Down, Left, Right, A, B, Start, Select];
            &[EACH; MAX_PLAYERS]
        },
    },
    width: WIDTH,
    height: HEIGHT,
    fps: sound::CLOCK / (LINE * 262) as f64,
    insert: |data, _| Ok(Box::new(PcEngine::new(data)?)),
    cpu: &HUC6280,
};

fn header<'a>(data: &Data<'a>) -> Option<&'a [u8]> {
    data.iter().find(|d| d.0 == HEADER).map(|d| d.1)
}

/// The console if the program is a HuCard.
pub fn console(data: &Data) -> Option<&'static Console> {
    Card::from_header(header(data)?).map(|_| &CONSOLE)
}

const RAM: u8 = 0xf8;
const HARDWARE: u8 = 0xff;
/// Clocks per step of the timer.
const TIMER_STEP: u64 = 1024;

// Interrupt sources, as in the registers that mask and report them.
const VIDEO: u8 = 2;
const TIMER: u8 = 4;

struct PcEngine {
    card: Card,
    rom: Vec<u8>,
    selected: u8,
    ram: [u8; BANK],
    /// The bank in each window.
    map: [u8; 8],
    fast: bool,
    video: Video,
    sound: Sound,
    masked: u8,
    timer_reload: u8,
    /// When the timer reaches the end, if it runs.
    timer_end: Option<u64>,
    timer_irq: bool,
    /// Controllers: lines SEL and CLR, and whose turn it is.
    lines: u8,
    turn: usize,
    pads: Inputs,
    stall: u32,
}

/// Where an access to the current map goes.
enum Place {
    Rom(usize),
    Ram(usize),
    Hardware(u16),
    Nothing,
}

impl PcEngine {
    fn new(data: &Data) -> Result<PcEngine, String> {
        let card = header(data).and_then(Card::from_header).ok_or("no card description")?;
        let place = |a: u64| (a >> 16) as usize * BANK + a as usize % BANK;
        let rom = collect(data, |a| (a < HEADER).then(|| place(a)));
        if rom.len() != card.banks * BANK || rom.is_empty() {
            return Err("the ROM is incomplete".into());
        }
        Ok(PcEngine {
            card,
            rom,
            selected: 0,
            ram: [0; BANK],
            map: [0; 8],
            fast: false,
            video: Video::new(),
            sound: Sound::new(),
            masked: 0,
            timer_reload: 0,
            timer_end: None,
            timer_irq: false,
            lines: 0,
            turn: 0,
            pads: Inputs::default(),
            stall: 0,
        })
    }

    fn place(&self, a: u16) -> Place {
        let at = a as usize % BANK;
        match self.map[a as usize / BANK] {
            n @ 0..=0x7f => Place::Rom(self.card.rom_bank(n, self.selected) * BANK + at),
            n if n & 0xfc == RAM => Place::Ram(at),
            HARDWARE => Place::Hardware(at as u16),
            _ => Place::Nothing,
        }
    }

    fn sync_timer(&mut self, now: u64) {
        while let Some(end) = self.timer_end.filter(|e| *e <= now) {
            self.timer_irq = true;
            self.timer_end = Some(end + (self.timer_reload as u64 + 1) * TIMER_STEP);
        }
    }

    fn requests(&self) -> u8 {
        (if self.video.irq() { VIDEO } else { 0 }) | (if self.timer_irq { TIMER } else { 0 })
    }

    fn read_pads(&self) -> u8 {
        use Button::*;
        // The console is an American one, without a CD-ROM drive.
        let ones = 0xb0;
        if self.lines & 2 != 0 {
            return ones;
        }
        let pad = self.pads.get(self.turn).copied().unwrap_or(Input::default());
        let order = if self.lines & 1 != 0 { [Up, Right, Down, Left] } else { [A, B, Select, Start] };
        order.iter().enumerate().fold(ones, |v, (n, b)| v | (!pad.held(*b) as u8) << n)
    }

    fn write_pads(&mut self, v: u8) {
        // CLR starts over, and SEL going up moves on to the next.
        if v & 2 != 0 {
            self.turn = 0;
        } else if v & 1 != 0 && self.lines & 1 == 0 {
            self.turn = (self.turn + 1).min(MAX_PLAYERS);
        }
        self.lines = v & 3;
    }

    fn read_hardware(&mut self, a: u16, now: u64) -> u8 {
        match a >> 10 {
            0 => {
                self.stall += 1;
                self.video.sync(now);
                self.video.read(a)
            }
            1 => {
                self.stall += 1;
                self.video.read_encoder(a)
            }
            3 => {
                self.sync_timer(now);
                let left = self.timer_end.map_or(self.timer_reload as u64, |end| (end - now - 1) / TIMER_STEP);
                left as u8 & 0x7f
            }
            4 => self.read_pads(),
            5 => {
                self.video.sync(now);
                self.sync_timer(now);
                match a & 3 {
                    2 => self.masked,
                    3 => self.requests(),
                    _ => 0,
                }
            }
            _ => 0xff,
        }
    }

    fn write_hardware(&mut self, a: u16, v: u8, now: u64) {
        match a >> 10 {
            0 => {
                self.stall += 1;
                self.video.sync(now);
                self.video.write(a, v);
            }
            1 => {
                self.stall += 1;
                self.video.sync(now);
                self.video.write_encoder(a, v);
            }
            2 => self.sound.write(a, v, now),
            3 => {
                self.sync_timer(now);
                if a & 1 == 0 {
                    self.timer_reload = v & 0x7f;
                } else if v & 1 == 0 {
                    self.timer_end = None;
                } else if self.timer_end.is_none() {
                    self.timer_end = Some(now + (self.timer_reload as u64 + 1) * TIMER_STEP);
                }
            }
            4 => self.write_pads(v),
            5 => {
                self.sync_timer(now);
                match a & 3 {
                    2 => self.masked = v & 7,
                    3 => self.timer_irq = false,
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

impl Bus for PcEngine {
    fn read(&mut self, a: u16, now: u64) -> u8 {
        match self.place(a) {
            Place::Rom(n) => self.rom[n],
            Place::Ram(n) => self.ram[n],
            Place::Hardware(n) => self.read_hardware(n, now),
            Place::Nothing => 0xff,
        }
    }

    fn write(&mut self, a: u16, v: u8, now: u64) {
        match self.place(a) {
            Place::Ram(n) => self.ram[n] = v,
            Place::Hardware(n) => self.write_hardware(n, v, now),
            Place::Rom(_) if self.card.switched && a & 0x1ffc == 0x1ff0 => self.selected = a as u8 & 3,
            _ => {}
        }
    }

    fn read_port(&mut self, port: u16, _: u64) -> u8 {
        // With several bits set, the hardware combines them.
        let chosen = |n: &usize| port >> n & 1 != 0;
        (0..8).filter(chosen).fold(0, |v, n| v | self.map[n])
    }

    fn write_port(&mut self, port: u16, v: u8, now: u64) {
        match port {
            PORT_SPEED => self.fast = v != 0,
            PORT_MAP.. => {
                for n in (0..8).filter(|n| port >> n & 1 != 0) {
                    self.map[n] = v;
                }
            }
            // The register select, and both halves of the data.
            _ => self.write_hardware([0, 2, 3][port as usize], v, now),
        }
    }

    fn clocks_per_cycle(&self) -> u32 {
        if self.fast {
            1
        } else {
            4
        }
    }

    fn peek(&self, a: u16) -> Option<u8> {
        match self.place(a) {
            Place::Rom(n) => Some(self.rom[n]),
            Place::Ram(n) => Some(self.ram[n]),
            _ => None,
        }
    }

    fn resolve(&self, a: u16) -> u32 {
        let bank = match self.place(a) {
            Place::Rom(n) => (n / BANK) as u32,
            _ => OTHER_BANKS + self.map[a as usize / BANK] as u32,
        };
        bank << 16 | a as u32
    }

    fn sync(&mut self, now: u64) {
        self.video.sync(now);
        self.sync_timer(now);
        self.sound.sync(now);
    }

    fn next_event(&self) -> u64 {
        self.video.next_event().min(self.timer_end.unwrap_or(u64::MAX))
    }

    fn take_stall(&mut self) -> u32 {
        std::mem::take(&mut self.stall)
    }
    fn take_nmi(&mut self) -> bool {
        false
    }
    fn irq(&self) -> bool {
        self.requests() & !self.masked != 0
    }
    fn irq_vector(&self) -> u16 {
        if self.requests() & !self.masked & TIMER != 0 {
            0xfffa
        } else {
            0xfff8
        }
    }

    fn take_frame(&mut self) -> Option<Frame<'_>> {
        std::mem::take(&mut self.video.frame_done).then_some(Frame {
            width: WIDTH,
            height: HEIGHT,
            pixels: &self.video.pixels,
        })
    }

    fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.sound.take(now, out);
    }

    fn set_input(&mut self, inputs: &Inputs) {
        self.pads = *inputs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn console() -> PcEngine {
        let rom: &[u8] = &[0; BANK];
        PcEngine::new(&[(0xe000, rom), (HEADER, b"PCE\0\x01\0\0")]).unwrap()
    }

    #[test]
    fn controllers_take_turns() {
        let mut c = console();
        let mut inputs = Inputs::default();
        inputs[0].press(Button::Right);
        inputs[0].press(Button::Start);
        inputs[1].press(Button::A);
        c.set_input(&inputs);
        let mut read = |v| {
            c.write_hardware(0x1000, v, 0);
            c.read_hardware(0x1000, 0) & 15
        };
        read(1);
        assert_eq!(read(3), 0);
        assert_eq!([1, 0, 1, 0].map(&mut read), [0b1101, 0b0111, 0b1111, 0b1110]);
        assert_eq!([1, 0, 1, 0, 1, 0, 1, 0].map(read), [15; 8], "nothing in the last ones");
    }

    #[test]
    fn timer_interrupt() {
        let mut c = console();
        c.write_hardware(0xc00, 2, 100);
        c.write_hardware(0xc01, 1, 100);
        assert_eq!(c.next_event().min(3 * 1024 + 100), LINE);
        assert_eq!([100, 1123, 1124].map(|t| c.read_hardware(0xc00, t)), [2, 2, 1]);
        c.sync_timer(3171);
        assert!(!c.irq());
        c.sync_timer(3172);
        assert_eq!((c.irq(), c.irq_vector()), (true, 0xfffa));
        c.write_hardware(0x1402, TIMER, 3200);
        assert!(!c.irq(), "masked");
        c.write_hardware(0x1402, 0, 3200);
        c.write_hardware(0x1403, 0, 3200);
        assert!(!c.irq(), "acknowledged");
        assert_eq!(c.timer_end, Some(3172 + 3072));
    }
}
