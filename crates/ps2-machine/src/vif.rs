//! The vector units and the interfaces in front of them (VIF), which unpack
//! data into their memory, upload their microprograms, start them, and pass
//! packets on to the graphics synthesizer.

use crate::gs::Gif;
use crate::machine::Machine;
use lift_mips::r5900::{Call, Micro, State};

/// Sizes of the memories of the two units, in words.
const DATA: [usize; 2] = [1024, 4096];
const CODE: [usize; 2] = [1024, 4096];

#[derive(Default)]
struct Vif {
    /// The command whose data is being collected, and how many words of it
    /// are still to come.
    command: u32,
    left: usize,
    data: Vec<u32>,
    /// Words of `direct` still to come.
    direct: usize,
    /// Position in the stream, in words.
    at: usize,
    cycle: u32,
    mode: u32,
    mask: u32,
    row: [u32; 4],
    col: [u32; 4],
    base: u32,
    offset: u32,
    tops: u32,
    top: u32,
    itops: u32,
    itop: u32,
    second_buffer: bool,
}

pub(crate) struct Vectors {
    vif: [Vif; 2],
    /// The microprograms: pairs of words.
    pub code: [Box<[u32]>; 2],
    micro: [Micro; 2],
    /// VU1. The registers of VU0 are those of the processor.
    pub vu1: Box<State>,
    /// Packets that microprograms send (path 1), and `direct` (path 2).
    kicked: Gif,
    direct: Gif,
}

impl Vectors {
    pub fn new() -> Self {
        let mut vu1 = Box::<State>::default();
        vu1.vumask = 1023;
        Vectors {
            vif: Default::default(),
            code: CODE.map(|n| vec![0; n].into()),
            micro: Default::default(),
            vu1,
            kicked: Gif::default(),
            direct: Gif::default(),
        }
    }
}

/// Words of data that a command has, and vectors that an unpack writes.
fn length(command: u32, cycle: u32) -> usize {
    let (code, num) = (command >> 24 & 0x7f, command >> 16 & 0xff);
    let num = if num == 0 { 256 } else { num as usize };
    match code {
        0x20 => 1,
        0x30 | 0x31 => 4,
        0x4a => 2 * num,
        0x60..=0x7f => {
            let (vn, vl) = (code as usize >> 2 & 3, code & 3);
            let bits = if vl == 3 { 16 } else { (32 >> vl) * (vn + 1) };
            let (cl, wl) = (cycle as usize & 0xff, cycle as usize >> 8 & 0xff);
            // Writing more than is read, only the first of each cycle have data.
            let read = if cl >= wl { num } else { cl * (num / wl.max(1)) + (num % wl.max(1)).min(cl) };
            (read * bits).div_ceil(32)
        }
        // A transparent transfer counts quadwords, which are taken as they come.
        _ => 0,
    }
}

impl Machine {
    /// Words that pass by the interface of unit `unit` without reaching it.
    pub(crate) fn vif_skip(&mut self, unit: usize, words: usize) {
        self.hw.vectors.vif[unit].at += words;
    }

    /// A word that arrived at the interface of unit `unit`.
    pub(crate) fn vif_word(&mut self, unit: usize, w: u32) {
        let v = &mut self.hw.vectors.vif[unit];
        v.at += 1;
        if v.direct > 0 {
            v.direct -= 1;
            v.data.push(w);
            if v.data.len() == 4 {
                let q = [v.data[0] as u64 | (v.data[1] as u64) << 32, v.data[2] as u64 | (v.data[3] as u64) << 32];
                v.data.clear();
                self.hw.vectors.direct.quad(q, &mut self.hw.gs);
            }
            return;
        }
        if v.left > 0 {
            v.left -= 1;
            v.data.push(w);
            if v.left == 0 {
                self.vif_command(unit);
            }
            return;
        }
        v.command = w;
        v.data.clear();
        let (code, immediate) = (w >> 24 & 0x7f, w & 0xffff);
        match code {
            0x50 | 0x51 => {
                // The data of `direct` is aligned to quadwords.
                v.left = (4 - v.at % 4) % 4;
                if v.left == 0 {
                    v.direct = 4 * if immediate == 0 { 0x1_0000 } else { immediate as usize };
                }
            }
            _ => {
                v.left = length(w, v.cycle);
                if v.left == 0 {
                    self.vif_command(unit);
                }
            }
        }
    }

    fn vif_command(&mut self, unit: usize) {
        let v = &mut self.hw.vectors.vif[unit];
        let (command, data) = (v.command, std::mem::take(&mut v.data));
        let (code, immediate) = (command >> 24 & 0x7f, command & 0xffff);
        match code {
            // Nothing to do, and waiting for what is already done.
            0x00 | 0x06 | 0x07 | 0x10 | 0x11 | 0x13 => {}
            0x01 => v.cycle = immediate,
            0x02 => {
                v.offset = immediate & 0x3ff;
                (v.second_buffer, v.tops) = (false, v.base);
            }
            0x03 => v.base = immediate & 0x3ff,
            0x04 => v.itops = immediate & 0x3ff,
            0x05 => v.mode = immediate & 3,
            // Start a microprogram, at an address or where the last one ended.
            0x14 | 0x15 | 0x17 => {
                (v.top, v.itop) = (v.tops, v.itops);
                v.second_buffer = !v.second_buffer;
                v.tops = v.base + if v.second_buffer { v.offset } else { 0 };
                self.run_vu(unit, (code != 0x17).then_some(immediate));
            }
            0x20 => v.mask = data[0],
            0x30 => v.row.copy_from_slice(&data),
            0x31 => v.col.copy_from_slice(&data),
            0x4a => {
                let to = &mut self.hw.vectors.code[unit];
                for (n, w) in data.into_iter().enumerate() {
                    let at = (2 * immediate as usize + n) % to.len();
                    to[at] = w;
                }
            }
            // The data of `direct` follows the words that align it.
            0x50 | 0x51 => v.direct = 4 * if immediate == 0 { 0x1_0000 } else { immediate as usize },
            0x60..=0x7f => self.unpack(unit, command, &data),
            _ => self.report(format!("the VIF command {code:#x}")),
        }
    }

    fn unpack(&mut self, unit: usize, command: u32, data: &[u32]) {
        let (code, num, immediate) = (command >> 24 & 0x7f, command >> 16 & 0xff, command & 0xffff);
        let v = &mut self.hw.vectors.vif[unit];
        let num = if num == 0 { 256 } else { num as usize };
        let (vn, vl) = (code as usize >> 2 & 3, code & 3);
        let (masked, unsigned) = (code & 0x10 != 0, immediate & 0x4000 != 0);
        let mut to = (immediate & 0x3ff) as usize;
        if immediate & 0x8000 != 0 {
            to += v.tops as usize;
        }
        let (cl, wl) = ((v.cycle & 0xff) as usize, (v.cycle >> 8 & 0xff).max(1) as usize);
        let memory = if unit == 0 { &mut self.cpu.vumem } else { &mut self.hw.vectors.vu1.vumem };
        let mut bit = 0;
        let mut take = |size: usize| {
            let raw = data.get(bit / 32).copied().unwrap_or(0) >> (bit % 32);
            bit += size;
            match size {
                32 => raw,
                16 if !unsigned => raw as u16 as i16 as u32,
                16 => raw as u16 as u32,
                _ if !unsigned => raw as u8 as i8 as u32,
                _ => raw as u8 as u32,
            }
        };
        for n in 0..num {
            let step = n % wl;
            let has_data = cl >= wl || step < cl;
            let mut q = [0; 4];
            if has_data {
                if vl == 3 {
                    // Four colours of 16 bits.
                    let c = take(16);
                    q = [(c & 31) << 3, (c >> 5 & 31) << 3, (c >> 10 & 31) << 3, (c >> 15 & 1) << 7];
                } else {
                    let size = 32 >> vl;
                    let mut read = [0; 4];
                    for r in read.iter_mut().take(vn + 1) {
                        *r = take(size);
                    }
                    q = match vn {
                        0 => [read[0]; 4],
                        1 => [read[0], read[1], read[0], read[1]],
                        _ => read,
                    };
                }
            }
            let skipped = if cl >= wl { n / wl * cl + step } else { n };
            let at = (to + skipped) % (DATA[unit] / 4) * 4;
            for (field, &value) in q.iter().enumerate() {
                let kind = if masked { v.mask >> (2 * field + 8 * step.min(3)) & 3 } else { 0 };
                // Without data there is nothing but the registers to write.
                let value = match kind {
                    0 if !has_data => v.row[field],
                    0 if vl != 3 && v.mode == 1 => value.wrapping_add(v.row[field]),
                    0 if vl != 3 && v.mode == 2 => {
                        v.row[field] = v.row[field].wrapping_add(value);
                        v.row[field]
                    }
                    0 => value,
                    1 => v.row[field],
                    2 => v.col[step.min(3)],
                    _ => continue,
                };
                memory[at + field] = value;
            }
        }
    }

    /// Run a microprogram to its end.
    pub(crate) fn run_vu(&mut self, unit: usize, start: Option<u32>) {
        let vectors = &mut self.hw.vectors;
        let mut micro = std::mem::take(&mut vectors.micro[unit]);
        if let Some(start) = start {
            micro.pc = start;
        }
        let (top, itop) = (vectors.vif[unit].top as u16, vectors.vif[unit].itop as u16);
        let code = std::mem::take(&mut vectors.code[unit]);
        let (gs, kicked) = (&mut self.hw.gs, &mut vectors.kicked);
        let mut kick = |memory: &[u32], mut at: u32| {
            // Quadwords up to the end of the packet; it wraps around.
            for _ in 0..1024 {
                let w = &memory[(at as usize & 1023) * 4..][..4];
                kicked.quad([w[0] as u64 | (w[1] as u64) << 32, w[2] as u64 | (w[3] as u64) << 32], gs);
                at += 1;
                if kicked.ended() {
                    break;
                }
            }
        };
        let call = Call { code: &code, top, itop, kick: &mut kick };
        let state = if unit == 0 { &mut self.cpu } else { &mut vectors.vu1 };
        let fine = state.run_micro(&mut micro, call);
        vectors.micro[unit] = micro;
        vectors.code[unit] = code;
        if !fine {
            self.report(format!("something a microprogram of VU{unit} does"));
        }
    }

    /// The memories of the vector units as the processor sees them: the word at
    /// `a`, if it is one of them.
    pub(crate) fn vu_memory(&mut self, a: u32) -> Option<&mut u32> {
        let at = (a.checked_sub(0x1100_0000)? / 4) as usize;
        let vectors = &mut self.hw.vectors;
        match at {
            0x0000..0x0400 => vectors.code[0].get_mut(at),
            0x1000..0x1400 => self.cpu.vumem.get_mut(at - 0x1000),
            0x2000..0x3000 => vectors.code[1].get_mut(at - 0x2000),
            0x3000..0x4000 => vectors.vu1.vumem.get_mut(at - 0x3000),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lift_runtime::{Config, Host};

    #[test]
    fn direct_data_after_the_words_of_a_tag_is_aligned() {
        let config = Config::parse(["--headless".to_string(), "--software".to_string()]).unwrap();
        let host = Host::open(config, crate::CONTROLLER, crate::WIDTH, crate::HEIGHT).unwrap();
        let program = crate::Program { entry: 0x100_0000, functions: &[], data: vec![] };
        let mut m = Machine::new(program, host).unwrap();
        // Two chained tags, each sending NOP and `direct` of one quadword.
        for (n, id) in [(0u32, 1u64), (1, 7)] {
            let at = 0x10_0000 + 32 * n;
            m.store64(at, 1 | id << 28);
            m.store64(at + 8, 0x5000_0001 << 32);
            // A packet of no registers, which ends itself.
            m.store64(at + 16, 0x8000);
            // Ignored here, but no command if read as one.
            m.store64(at + 24, 0x0b00_0000_0b00_0000);
        }
        m.port_write(0x1000_9030, 0x10_0000);
        m.port_write(0x1000_9000, 0x145);
        assert!(m.reported.is_empty(), "{:?}", m.reported);
    }
}
