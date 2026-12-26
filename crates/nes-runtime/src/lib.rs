//! Nintendo Entertainment System (NTSC) for recompiled cartridges.
//!
//! Implemented: the picture processor dot by dot, the boards listed in
//! [`lift_nes::MAPPERS`], sprite DMA, all interrupts, all sound channels, two
//! controllers, and battery-backed RAM. Not implemented: colour emphasis, PAL
//! timing, adapters for four players, and cycles stolen by samples.

mod apu;
mod cart;
mod ppu;

use apu::Apu;
use cart::Cart;
use lift_runtime::sound::Sample;
use lift_runtime::{Button, Controller, Frame, Inputs};
use mos6502_machine::{Bus, Console, Data, RP2A03};
use ppu::{Ppu, HEIGHT, WIDTH};

pub static CONSOLE: Console = Console {
    controller: Controller {
        id: "nes",
        name: "Nintendo Entertainment System",
        players: {
            use Button::*;
            const EACH: &[Button] = &[Up, Down, Left, Right, A, B, Start, Select];
            &[EACH; 2]
        },
    },
    width: WIDTH,
    height: HEIGHT,
    fps: 60.0988,
    insert: |data, setup| Ok(Box::new(Nes::new(data, setup.saved)?)),
    extras: &[],
    cpu: &RP2A03,
};

/// The console if the program is an NES cartridge.
pub fn console(data: &Data) -> Option<&'static Console> {
    data.iter().any(|d| d.0 == lift_nes::HEADER && d.1.starts_with(b"NES\x1a")).then_some(&CONSOLE)
}

struct Nes {
    ram: [u8; 0x800],
    cart: Cart,
    ppu: Ppu,
    apu: Apu,
    /// Picture dots completed.
    dots: u64,
    /// Buttons held on each controller.
    buttons: [u8; 2],
    /// Shift registers of the controllers, and whether they are being loaded.
    pads: [u8; 2],
    strobe: bool,
    stall: u32,
}

impl Nes {
    fn new(data: &Data, saved: Option<Vec<u8>>) -> Result<Nes, String> {
        Ok(Nes {
            ram: [0; 0x800],
            cart: Cart::new(data, saved)?,
            ppu: Ppu::new(),
            apu: Apu::new(),
            dots: 0,
            buttons: [0; 2],
            pads: [0; 2],
            strobe: false,
            stall: 0,
        })
    }

    fn sync_ppu(&mut self, now: u64) {
        while self.dots < now * 3 {
            self.ppu.step(&mut self.cart);
            self.dots += 1;
        }
    }

    fn sync_apu(&mut self, now: u64) {
        self.apu.sync(now, &|a| self.cart.prg(a));
    }
}

impl Bus for Nes {
    fn read(&mut self, a: u16, now: u64) -> u8 {
        match a {
            0..=0x1fff => self.ram[a as usize & 0x7ff],
            0x2000..=0x3fff => {
                self.sync_ppu(now);
                self.ppu.read(&mut self.cart, a)
            }
            0x4015 => {
                self.sync_apu(now);
                self.apu.read_status()
            }
            0x4016 | 0x4017 => {
                if self.strobe {
                    self.pads = self.buttons;
                }
                let pad = &mut self.pads[a as usize & 1];
                let v = *pad & 1;
                // Ones follow after the eight buttons.
                *pad = *pad >> 1 | 0x80;
                0x40 | v
            }
            0x6000..=0x7fff => self.cart.ram[a as usize & 0x1fff],
            0x8000.. => self.cart.prg(a),
            // Nothing answers; the bus keeps the last byte of the address.
            _ => (a >> 8) as u8,
        }
    }

    fn write(&mut self, a: u16, v: u8, now: u64) {
        match a {
            0..=0x1fff => self.ram[a as usize & 0x7ff] = v,
            0x2000..=0x3fff => {
                self.sync_ppu(now);
                self.ppu.write(&mut self.cart, a, v);
            }
            0x4014 => {
                self.sync_ppu(now);
                for n in 0..256 {
                    let b = self.read((v as u16) << 8 | n, now);
                    self.ppu.write_oam(b);
                }
                self.stall += 513 + (now & 1) as u32;
            }
            0x4016 => {
                if self.strobe || v & 1 != 0 {
                    self.pads = self.buttons;
                }
                self.strobe = v & 1 != 0;
            }
            0x4000..=0x4017 => {
                self.sync_apu(now);
                self.apu.write(a, v, now, &|a| self.cart.prg(a));
            }
            0x6000..=0x7fff => {
                self.cart.ram[a as usize & 0x1fff] = v;
                self.cart.ram_written = true;
            }
            0x8000.. => {
                self.sync_ppu(now);
                // It may be playing samples from the bank.
                self.sync_apu(now);
                self.cart.write_register(a, v);
            }
            _ => {}
        }
    }

    fn peek(&self, a: u16) -> Option<u8> {
        match a {
            0..=0x1fff => Some(self.ram[a as usize & 0x7ff]),
            0x6000..=0x7fff => Some(self.cart.ram[a as usize & 0x1fff]),
            0x8000.. => Some(self.cart.prg(a)),
            _ => None,
        }
    }

    fn resolve(&self, a: u16) -> u32 {
        match a {
            0..=0x1fff => a as u32 & 0x7ff,
            0x8000.. => self.cart.resolve(a),
            _ => a as u32,
        }
    }

    fn sync(&mut self, now: u64) {
        self.sync_ppu(now);
        self.sync_apu(now);
    }

    fn next_event(&self) -> u64 {
        if self.ppu.nmi || self.ppu.frame_done {
            return 0;
        }
        let mut dots = self.ppu.until_vblank();
        if self.cart.counts_lines() && self.ppu.rendering() {
            // Look again after each line's clock, at dot 260 or 324.
            let dot = self.ppu.dot as u64;
            dots = dots.min(if dot <= 260 { 261 - dot } else { ppu::DOTS + 261 - dot }).min(match dot {
                261..=324 => 325 - dot,
                _ => u64::MAX,
            });
        }
        (self.dots + dots).div_ceil(3).min(self.apu.next_event())
    }

    fn take_stall(&mut self) -> u32 {
        std::mem::take(&mut self.stall)
    }
    fn take_nmi(&mut self) -> bool {
        std::mem::take(&mut self.ppu.nmi)
    }
    fn irq(&self) -> bool {
        self.cart.irq || self.apu.irq()
    }

    fn take_frame(&mut self) -> Option<Frame<'_>> {
        std::mem::take(&mut self.ppu.frame_done).then_some(Frame {
            width: WIDTH,
            height: HEIGHT,
            pixels: &self.ppu.pixels,
        })
    }

    fn take_sound(&mut self, now: u64, out: &mut Vec<Sample>) {
        self.apu.take_sound(now, out);
    }

    fn set_input(&mut self, inputs: &Inputs) {
        use Button::*;
        let order = [A, B, Select, Start, Up, Down, Left, Right];
        self.buttons = std::array::from_fn(|player| {
            order.iter().enumerate().fold(0, |v, (n, b)| v | (inputs[player].held(*b) as u8) << n)
        });
    }

    fn save_data(&self) -> Option<&[u8]> {
        (self.cart.battery() && self.cart.ram_written).then_some(&self.cart.ram[..])
    }
}
