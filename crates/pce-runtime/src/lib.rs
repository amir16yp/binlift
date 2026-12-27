//! PC Engine and TurboGrafx-16 for recompiled HuCards.
//!
//! Implemented: the video chip with all its interrupts and copies, all of the
//! sound generator, the timer, memory mapping, controllers with two or six
//! buttons on a multitap, memory for saved games, the second video chip of the
//! SuperGrafx, and the CD-ROM drive with its sound, the memory of the Super
//! System Card, and the Arcade Card.
//!
//! The drive needs the program on the System Card, which is then the HuCard to
//! recompile. Not implemented: the graphics that some discs have next to their
//! music (CD+G).

mod arcade;
mod cd;
mod sound;
mod video;

use arcade::ArcadeCard;
use cd::Cd;
use lift_pce::disc::Disc;
use lift_pce::{ram_bank, Card, BANK, HEADER, OTHER_BANKS, PATCHED};
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Controller, Frame, Input, Inputs, MAX_PLAYERS};
use mos6502_machine::{collect, Bus, Console, Data, Overlays, Setup, HUC6280, PORT_MAP, PORT_SPEED};
use sound::Sound;
use video::{Video, HEIGHT, LINE, WIDTH};

pub static CONSOLE: Console = Console {
    controller: Controller {
        id: "pcengine",
        name: "PC Engine / TurboGrafx-16",
        players: {
            use Button::*;
            const EACH: &[Button] = &[Up, Down, Left, Right, A, B, X, Y, L, R, Start, Select];
            &[EACH; MAX_PLAYERS]
        },
    },
    width: WIDTH,
    height: HEIGHT,
    fps: sound::CLOCK / (LINE * 262) as f64,
    insert: |data, setup| Ok(Box::new(PcEngine::new(data, setup)?)),
    extras: &[
        ("six-buttons", "controllers with buttons III to VI (X, Y, L, R)"),
        ("supergrafx", "a SuperGrafx, which is chosen by itself if the program seems to need it"),
        ("pc-engine", "no SuperGrafx, whatever the program seems to need"),
        ("japanese", "report a Japanese console instead of an American one"),
    ],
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
/// The memory for saved games. Programs unlock it before they write to it.
const SAVES: u8 = 0xf7;
const SAVES_SIZE: usize = 0x800;
/// As a console with a drive sets it up: no files, and where they would end.
const EMPTY_SAVES: [u8; 8] = *b"HUBM\x00\x88\x10\x80";
const HARDWARE: u8 = 0xff;
/// Clocks per step of the timer.
const TIMER_STEP: u64 = 1024;

// Interrupt sources, as in the registers that mask and report them.
const DRIVE: u8 = 1;
const VIDEO: u8 = 2;
const TIMER: u8 = 4;

struct PcEngine {
    card: Card,
    /// Populous has 32K of RAM where its ROM would be seen again.
    card_ram: bool,
    rom: Vec<u8>,
    selected: u8,
    /// All that is not ROM, by its place in the whole address space of 2M.
    ram: Vec<u8>,
    overlays: Overlays,
    saves: Vec<u8>,
    saves_unlocked: bool,
    saves_written: bool,
    drive: Option<(Cd, ArcadeCard)>,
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
    /// Controllers with six buttons report the others every second time.
    six_buttons: bool,
    others: [bool; MAX_PLAYERS],
    japanese: bool,
    stall: u32,
}

/// Where an access to the current map goes.
enum Place {
    Rom(usize),
    Ram(usize),
    Saves(usize),
    Arcade(usize),
    Hardware(u16),
    Nothing,
}

impl PcEngine {
    fn new(data: &Data, setup: Setup) -> Result<PcEngine, String> {
        let card = header(data).and_then(Card::from_header).ok_or("no card description")?;
        let place = |a: u64| (a >> 16) as usize * BANK + a as usize % BANK;
        let rom = collect(data, |a| (a < HEADER).then(|| place(a)));
        if rom.len() != card.banks * BANK || rom.is_empty() {
            return Err("the ROM is incomplete".into());
        }
        let drive = match &setup.disc {
            Some(path) => Some((Cd::new(Disc::open(path)?), ArcadeCard::new())),
            None => None,
        };
        let supergrafx = card.supergrafx && !setup.has("pc-engine") || setup.has("supergrafx");
        let mut saves = setup.saved.clone().unwrap_or(EMPTY_SAVES.to_vec());
        saves.resize(SAVES_SIZE, 0);
        Ok(PcEngine {
            card,
            card_ram: rom.get(0x1f26..0x1f2e) == Some(b"POPULOUS"),
            rom,
            selected: 0,
            ram: vec![0; 0x100 * BANK],
            overlays: Overlays::new(data, &HUC6280, BANK, ram_bank, PATCHED),
            saves,
            saves_unlocked: false,
            saves_written: false,
            drive,
            map: [0; 8],
            fast: false,
            video: Video::new(1 + supergrafx as usize),
            sound: Sound::new(),
            masked: 0,
            timer_reload: 0,
            timer_end: None,
            timer_irq: false,
            lines: 0,
            turn: 0,
            pads: Inputs::default(),
            six_buttons: setup.has("six-buttons"),
            others: [false; MAX_PLAYERS],
            japanese: setup.has("japanese"),
            stall: 0,
        })
    }

    fn place(&self, a: u16) -> Place {
        let at = a as usize % BANK;
        let bank = self.map[a as usize / BANK];
        let ram = Place::Ram(bank as usize * BANK + at);
        match bank {
            // The System Card, or what is plugged in instead of it.
            0x40..=0x43 if self.drive.is_some() => Place::Arcade(bank as usize & 3),
            0x68..=0x87 if self.drive.is_some() => ram,
            0x40..=0x43 if self.card_ram => ram,
            SAVES if at < SAVES_SIZE => Place::Saves(at),
            n @ 0..=0x7f => Place::Rom(self.card.rom_bank(n, self.selected) * BANK + at),
            n if n & 0xfc == RAM && self.video.is_double() => ram,
            n if n & 0xfc == RAM => Place::Ram(RAM as usize * BANK + at),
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
        let on = |on: bool, bit: u8| if on { bit } else { 0 };
        let drive = self.drive.as_ref().is_some_and(|d| d.0.irq());
        on(self.video.irq(), VIDEO) | on(self.timer_irq, TIMER) | on(drive, DRIVE)
    }

    fn read_pads(&self) -> u8 {
        use Button::*;
        let ones = 0x30 | (self.japanese as u8) << 6 | (self.drive.is_none() as u8) << 7;
        if self.lines & 2 != 0 {
            return ones;
        }
        let pad = self.pads.get(self.turn).copied().unwrap_or(Input::default());
        let others = self.six_buttons && self.others.get(self.turn).is_some_and(|o| *o);
        if others && self.lines & 1 != 0 {
            // All directions at once tell that the other buttons follow.
            return ones;
        }
        let order = if others {
            [X, Y, L, R]
        } else if self.lines & 1 != 0 {
            [Up, Right, Down, Left]
        } else {
            [A, B, Select, Start]
        };
        order.iter().enumerate().fold(ones, |v, (n, b)| v | (!pad.held(*b) as u8) << n)
    }

    fn write_pads(&mut self, v: u8) {
        // CLR starts over, and SEL going up moves on to the next.
        let up = v & 1 != 0 && self.lines & 1 == 0;
        if let Some(o) = self.others.get_mut(self.turn).filter(|_| up) {
            *o = !*o;
        }
        if v & 2 != 0 {
            self.turn = 0;
        } else if up {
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
            6 => self.read_drive(a, now),
            _ => 0xff,
        }
    }

    /// The page of the drive, which also has the lock of the saved games.
    fn read_drive(&mut self, a: u16, now: u64) -> u8 {
        if a & 0xf == 3 && a & 0xc0 == 0 && a & 0x300 == 0 {
            self.saves_unlocked = false;
        }
        let Some((cd, arcade)) = &mut self.drive else { return 0xff };
        match a & 0x3ff {
            // The Super System Card, and how much memory it has.
            0xc1 | 0xc5 => 0xaa,
            0xc2 | 0xc6 => 0x55,
            0xc3 | 0xc7 => 3,
            0..=0xff => {
                cd.sync(now);
                cd.read(a, now)
            }
            0x200..=0x2ff => arcade.read(a),
            _ => 0xff,
        }
    }

    fn write_drive(&mut self, a: u16, v: u8, now: u64) {
        if a & 0x3ff == 7 {
            self.saves_unlocked = v & 0x80 != 0;
        }
        let Some((cd, arcade)) = &mut self.drive else { return };
        match a & 0x3ff {
            0..=0xbf => {
                cd.sync(now);
                cd.write(a, v, now);
            }
            0x200..=0x2ff => arcade.write(a, v),
            _ => {}
        }
    }

    fn write_hardware(&mut self, a: u16, v: u8, now: u64) {
        match a >> 10 {
            0 => {
                self.stall += 1;
                self.video.sync(now);
                self.video.write(a, v, now);
            }
            1 => {
                self.stall += 1;
                self.video.sync(now);
                self.video.write_encoder(a, v, now);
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
            6 => self.write_drive(a, v, now),
            _ => {}
        }
    }
}

impl Bus for PcEngine {
    fn read(&mut self, a: u16, now: u64) -> u8 {
        match self.place(a) {
            Place::Rom(n) => self.rom[n],
            Place::Ram(n) => self.ram[n],
            Place::Saves(n) if self.saves_unlocked => self.saves[n],
            Place::Saves(_) => 0xff,
            Place::Arcade(n) => self.drive.as_mut().map_or(0xff, |d| d.1.load(n)),
            Place::Hardware(n) => self.read_hardware(n, now),
            Place::Nothing => 0xff,
        }
    }

    fn write(&mut self, a: u16, v: u8, now: u64) {
        match self.place(a) {
            Place::Ram(n) => {
                let old = std::mem::replace(&mut self.ram[n], v);
                self.overlays.write((n / BANK) as u32, n % BANK, old, v);
            }
            Place::Saves(n) if self.saves_unlocked => {
                self.saves_written |= self.saves[n] != v;
                self.saves[n] = v;
            }
            Place::Arcade(n) => {
                if let Some(d) = &mut self.drive {
                    d.1.store(n, v);
                }
            }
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
            _ => {
                self.stall += 1;
                self.video.sync(now);
                self.video.write_direct([0, 2, 3][port as usize], v);
            }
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
            Place::Ram(n) => {
                let bank = (n / BANK) as u32;
                self.overlays.bank(bank, a).unwrap_or(OTHER_BANKS + bank)
            }
            _ => OTHER_BANKS + self.map[a as usize / BANK] as u32,
        };
        bank << 16 | a as u32
    }

    fn sync(&mut self, now: u64) {
        self.video.sync(now);
        self.sync_timer(now);
        self.sound.sync(now);
        if let Some((cd, _)) = &mut self.drive {
            cd.sync(now);
        }
        self.overlays.changed = false;
    }

    fn set_lifted(&mut self, starts: &[u32]) {
        self.overlays.set_lifted(starts, |bank| &self.ram[bank as usize * BANK..][..BANK]);
    }

    fn save_data(&self) -> Option<&[u8]> {
        self.saves_written.then_some(&self.saves)
    }

    fn next_event(&self) -> u64 {
        if self.overlays.changed {
            // Lifted code has to check whether it is still there.
            return 0;
        }
        let drive = self.drive.as_ref().map_or(u64::MAX, |d| d.0.next_event());
        self.video.next_event().min(self.timer_end.unwrap_or(u64::MAX)).min(drive)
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
        match self.requests() & !self.masked {
            r if r & TIMER != 0 => 0xfffa,
            r if r & VIDEO != 0 => 0xfff8,
            _ => 0xfff6,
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
        let from = out.len();
        self.sound.take(now, out);
        if let Some((cd, _)) = &mut self.drive {
            cd.take_sound(now, &mut out[from..]);
        }
    }

    fn set_input(&mut self, inputs: &Inputs) {
        self.pads = *inputs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(names: &[&str]) -> PcEngine {
        let rom: &[u8] = &[0; BANK];
        let setup = Setup { with: names.iter().map(|n| n.to_string()).collect(), ..Setup::default() };
        PcEngine::new(&[(0xe000, rom), (HEADER, b"PCE\0\x01\0\0")], setup).unwrap()
    }

    fn console() -> PcEngine {
        with(&[])
    }

    #[test]
    fn six_buttons_take_two_turns() {
        let mut c = with(&["six-buttons", "japanese"]);
        let mut inputs = Inputs::default();
        inputs[0].press(Button::Left);
        inputs[0].press(Button::B);
        inputs[0].press(Button::Y);
        c.set_input(&inputs);
        let mut scan = || {
            [1, 3, 1, 0].map(|v| {
                c.write_hardware(0x1000, v, 0);
                c.read_hardware(0x1000, 0)
            })
        };
        let (one, two, three) = (scan(), scan(), scan());
        let buttons = |s: [u8; 4]| [s[2], s[3]];
        // Which comes first is up to chance.
        assert_eq!(buttons(one), buttons(three));
        let mut both = [buttons(one), buttons(two)];
        both.sort();
        assert_eq!(both, [[0xf0, 0xfd], [0xf7, 0xfd]]);
    }

    #[test]
    fn saved_games_are_locked() {
        let mut c = console();
        c.map[2] = SAVES;
        c.map[0] = HARDWARE;
        c.write(0x4000, 1, 0);
        assert_eq!((c.read(0x4000, 0), c.save_data()), (0xff, None));
        c.write(0x1807, 0x80, 0);
        assert_eq!([0, 1, 5].map(|n| c.read(0x4000 + n, 0)), [b'H', b'U', 0x88]);
        c.write(0x4010, 7, 0);
        assert_eq!(c.save_data().unwrap()[0x10], 7);
        c.read(0x1803, 0);
        assert_eq!(c.read(0x4010, 0), 0xff);
    }

    #[test]
    fn memory_of_the_supergrafx() {
        for (name, value) in [("supergrafx", 1), ("pc-engine", 2)] {
            let mut c = with(&[name]);
            (c.map[1], c.map[2]) = (RAM, RAM + 1);
            c.write(0x2000, 1, 0);
            c.write(0x4000, 2, 0);
            assert_eq!(c.read(0x2000, 0), value, "{name}");
        }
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
