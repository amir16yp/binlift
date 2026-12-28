//! The memory map.

use crate::machine::Gba;
use crate::ppu::vram_index;

fn get<const N: usize>(m: &[u8], a: usize) -> [u8; N] {
    m.get(a..a + N).map_or([0; N], |b| b.try_into().unwrap())
}

/// Where lifted code finds the memory it accesses itself; see
/// `lift_gba`'s definitions of `@bl_load8` and the rest. There is one machine
/// in a program.
#[no_mangle]
pub static mut bl_ewram: *mut u8 = std::ptr::null_mut();
#[no_mangle]
pub static mut bl_iwram: *mut u8 = std::ptr::null_mut();
#[no_mangle]
pub static mut bl_rom: *const u8 = std::ptr::null();
#[no_mangle]
pub static mut bl_rom_length: usize = 0;

impl Gba {
    /// Set the addresses above. The memory is not moved once the machine is
    /// built.
    pub(crate) fn publish_memory(&mut self) {
        // SAFETY: written once, before any lifted code runs.
        unsafe {
            bl_ewram = self.ewram.as_mut_ptr();
            bl_iwram = self.iwram.as_mut_ptr();
            bl_rom = self.rom.as_ptr();
            bl_rom_length = self.rom.len();
        }
    }

    /// Plain memory at `a`, already masked for mirroring. Accesses are
    /// aligned, and every region size is a multiple of four.
    fn read_mem<const N: usize>(&self, a: u32) -> [u8; N] {
        let x = a as usize;
        match a >> 24 {
            2 => get(&self.ewram, x & 0x3_ffff),
            3 => get(&self.iwram, x & 0x7fff),
            5 => get(&self.ppu.palette, x & 0x3ff),
            6 => get(&self.ppu.vram, vram_index(a)),
            7 => get(&self.ppu.oam, x & 0x3ff),
            8..=13 => get(&self.rom, x & 0x1ff_ffff),
            _ => [0; N],
        }
    }

    fn write_mem<const N: usize>(&mut self, a: u32, v: [u8; N]) {
        let x = a as usize;
        let (m, at): (&mut [u8], usize) = match a >> 24 {
            2 => (&mut self.ewram, x & 0x3_ffff),
            3 => (&mut self.iwram, x & 0x7fff),
            5 => (&mut self.ppu.palette, x & 0x3ff),
            6 => (&mut self.ppu.vram, vram_index(a)),
            7 => (&mut self.ppu.oam, x & 0x3ff),
            _ => return,
        };
        self.ppu.changed |= (5..=7).contains(&(a >> 24));
        m[at..at + N].copy_from_slice(&v);
    }

    pub fn load8(&mut self, a: u32) -> u8 {
        match a >> 24 {
            4 => (self.io_read(a & !1) >> (8 * (a & 1))) as u8,
            14 | 15 => self.save.read(a),
            _ => self.read_mem::<1>(a)[0],
        }
    }

    pub fn load16(&mut self, a: u32) -> u16 {
        match a >> 24 {
            4 => self.io_read(a & !1),
            // The save chip has an 8-bit bus: its byte appears on all lanes.
            14 | 15 => self.save.read(a) as u16 * 0x0101,
            13 if self.save.on_serial_line(a, self.rom.len()) => self.save.read_bit() as u16,
            _ => u16::from_le_bytes(self.read_mem(a & !1)),
        }
    }

    pub fn load32(&mut self, a: u32) -> u32 {
        match a >> 24 {
            4 => {
                let a = a & !3;
                self.io_read(a) as u32 | (self.io_read(a + 2) as u32) << 16
            }
            14 | 15 => self.save.read(a) as u32 * 0x0101_0101,
            _ => u32::from_le_bytes(self.read_mem(a & !3)),
        }
    }

    pub fn store8(&mut self, a: u32, v: u8) {
        match a >> 24 {
            4 => self.io_write8(a, v),
            // Video memory has no byte writes: palette and background VRAM
            // store the byte twice, sprite memory ignores it.
            5 => self.write_mem(a & !1, [v, v]),
            6 if vram_index(a) < self.ppu.sprite_vram() => self.write_mem(a & !1, [v, v]),
            6 | 7 => {}
            14 | 15 => self.save.write(a, v),
            _ => self.write_mem(a, [v]),
        }
    }

    pub fn store16(&mut self, a: u32, v: u16) {
        match a >> 24 {
            4 => self.io_write16(a & !1, v),
            14 | 15 => self.save.write(a, (v >> (8 * (a & 1))) as u8),
            13 if self.save.on_serial_line(a, self.rom.len()) => self.save.write_bit(v & 1 != 0),
            _ => self.write_mem(a & !1, v.to_le_bytes()),
        }
    }

    pub fn store32(&mut self, a: u32, v: u32) {
        match a >> 24 {
            4 => {
                let a = a & !3;
                self.io_write16(a, v as u16);
                self.io_write16(a + 2, (v >> 16) as u16);
            }
            14 | 15 => self.save.write(a, (v >> (8 * (a & 3))) as u8),
            _ => self.write_mem(a & !3, v.to_le_bytes()),
        }
    }
}
