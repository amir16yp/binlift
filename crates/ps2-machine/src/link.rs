//! The link (SIF) to a second processor that runs its modules, when the disc
//! brings them; otherwise [`crate::iop`] stands in for it.

use crate::machine::Machine;
use crate::sub::{Pad, Sub, Transfer};
use lift_runtime::abi::Program;
use lift_runtime::sound::Sample;
use std::path::Path;

/// The DMA channel from the IOP, in the status of the controller.
const SIF0: u32 = 5;
/// The command that restarts the IOP.
const RESET: u32 = 0x8000_0003;
/// Cycles of this processor in one of the other's.
const RATIO: u64 = 8;
/// Cycles that the other processor is given to start.
const BOOT_TIME: u64 = 40 * 36_864_000 / 10;

pub(crate) struct Link {
    pub sub: Box<Sub>,
    /// The time of this processor up to which the other has run.
    ran: u64,
    /// Software registers of the link.
    registers: std::collections::HashMap<u32, u32>,
    pictures: u32,
}

impl Link {
    /// Start the processor of the disc's console, running `program` for what of
    /// it was lifted. `None` when the disc has no modules to start it from.
    pub fn start(disc: &Path, program: Program, save: Option<&Path>) -> Result<Option<Link>, String> {
        let mut disc = crate::iop::open_disc(disc)?;
        let Some(collected) = lift_ps2::irx::collect(&mut disc) else { return Ok(None) };
        let mut sub = Sub::new(collected.link()?, &collected.boot, program);
        sub.disc = Some(disc);
        if let Some(save) = save {
            for (slot, name) in ["card1.ps2", "card2.ps2"].into_iter().enumerate() {
                sub.insert_card(slot, save.join(name));
            }
        }
        sub.plug(0, Some(Pad { buttons: 0xffff, sticks: [128; 4] }));
        let mut left = BOOT_TIME;
        while !sub.booted() && !sub.stopped && left > 0 {
            sub.run(100_000);
            left = left.saturating_sub(100_000);
        }
        if !sub.booted() {
            return Err("the second processor did not start".into());
        }
        Ok(Some(Link { sub, ran: 0, registers: Default::default(), pictures: 0 }))
    }
}

impl Machine {
    /// Let the other processor catch up, and take what it has sent.
    pub(crate) fn link_tick(&mut self) {
        let Some(link) = &mut self.link else { return };
        let cycles = (self.now - link.ran) / RATIO;
        if cycles >= 512 {
            link.ran += cycles * RATIO;
            link.sub.run(cycles);
        }
        while let Some(link) = &mut self.link {
            let Some(next) = link.sub.hw.outgoing.front() else { return };
            let (to, interrupt) = (next.to, next.interrupt);
            // A packet waits until the one before it has been taken: the
            // program clears its size.
            if interrupt && (self.hw.dma_pending(SIF0) || self.load8(to) != 0) {
                return;
            }
            let Some(link) = &mut self.link else { return };
            let Some(t) = link.sub.hw.outgoing.pop_front() else { return };
            match self.memory(t.to, t.data.len()) {
                Some(m) => m.copy_from_slice(&t.data),
                None => self.report(format!("a transfer from the IOP to {to:#010x}")),
            }
            if interrupt {
                self.hw.raise_dma(SIF0);
            }
        }
    }

    /// `sceSifSetDma` towards the other processor.
    pub(crate) fn link_send(&mut self, list: u32, count: u32) {
        for n in 0..count.min(64) {
            let [from, to, size, mode] = [0, 4, 8, 12].map(|k| self.load32(list.wrapping_add(16 * n + k)));
            let data: Vec<u8> = (0..size.min(2 << 20)).map(|k| self.load8(from.wrapping_add(k))).collect();
            let Some(link) = &mut self.link else { return };
            // Commands arrive in the buffer that the other end named.
            let command = to == link.sub.hw.smcom;
            let word = |at: usize| data.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().expect("four")));
            let Some(link) = &mut self.link else { return };
            if command && word(8) == Some(RESET) {
                link.sub.reset();
                continue;
            }
            link.sub.receive(Transfer { to, data, interrupt: command || mode & 4 != 0 });
        }
    }

    pub(crate) fn link_register(&self, n: u32) -> Option<u32> {
        let link = self.link.as_ref()?;
        let hw = &link.sub.hw;
        Some(match n {
            1 => hw.mscom,
            2 => hw.smcom,
            3 => hw.msflg,
            4 => hw.smflg,
            _ => link.registers.get(&n).copied().unwrap_or(0),
        })
    }

    pub(crate) fn set_link_register(&mut self, n: u32, v: u32) {
        let Some(link) = &mut self.link else { return };
        let hw = &mut link.sub.hw;
        match n {
            1 => hw.mscom = v,
            2 => hw.smcom = v,
            // This end sets its own flags and clears the other's.
            3 => hw.msflg |= v,
            4 => hw.smflg &= !v,
            _ => {
                link.registers.insert(n, v);
            }
        }
    }

    pub(crate) fn link_blank(&mut self, end: bool) {
        let Some(link) = &mut self.link else { return };
        link.sub.blank(end);
        if !end {
            link.pictures += 1;
            if link.pictures % 60 == 0 {
                link.sub.save_cards();
            }
        }
    }

    /// The sound of the last picture, when the other processor makes it.
    pub(crate) fn link_sound(&mut self) -> Option<Vec<Sample>> {
        self.link.as_mut().map(|l| l.sub.take_sound())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lift_runtime::{Config, Host};

    /// Where this end receives, and where packets are built.
    const RECEIVE: u32 = 0x10_0000;
    const PACKET: u32 = 0x10_1000;
    const DATA: u32 = 0x10_2000;
    const LIST: u32 = 0x10_3000;

    /// Send data, then a command of `words` after the header.
    fn send(m: &mut Machine, data: Option<(u32, &[u8])>, command: u32, option: u32, words: &[u32]) {
        let mut count = 0;
        let mut entry = |m: &mut Machine, from: u32, to: u32, size: usize, mode: u32| {
            for (k, v) in [from, to, size as u32, mode].into_iter().enumerate() {
                m.store32(LIST + 16 * count + 4 * k as u32, v);
            }
            count += 1;
        };
        if let Some((to, bytes)) = data {
            for (k, &b) in bytes.iter().enumerate() {
                m.store8(DATA + k as u32, b);
            }
            entry(m, DATA, to, bytes.len(), 0);
        }
        let size = 16 + 4 * words.len();
        for (k, &v) in [size as u32, 0, command, option].iter().chain(words).enumerate() {
            m.store32(PACKET + 4 * k as u32, v);
        }
        let to = m.sif_register(2);
        entry(m, PACKET, to, size, 0x44);
        m.sif_send(LIST, count);
    }

    /// Wait for a packet with a command, and return its words.
    fn packet(m: &mut Machine, command: u32) -> [u32; 12] {
        for _ in 0..4_000 {
            m.now += 100_000;
            m.link_tick();
            if m.load8(RECEIVE) != 0 {
                let words = std::array::from_fn(|k| m.load32(RECEIVE + 4 * k as u32));
                m.store8(RECEIVE, 0);
                m.port_write(0x1000_e010, 1 << SIF0);
                if words[2] == command {
                    return words;
                }
            }
        }
        panic!("no packet {command:#x} arrived");
    }

    /// The server of a service and its buffer, asking until it is there.
    fn bind(m: &mut Machine, service: u32) -> (u32, u32) {
        for _ in 0..200 {
            send(m, None, 0x8000_0009, 0, &[1, PACKET, 2, 3, service]);
            let end = packet(m, 0x8000_0008);
            if end[9] != 0 {
                return (end[9], end[10]);
            }
            m.now += 3_000_000;
            m.link_tick();
        }
        panic!("the service {service:#x} did not appear");
    }

    /// The protocol of the program's processor against the modules of the disc
    /// that `PS2_DISC` names. Skipped without one.
    #[test]
    fn the_modules_of_a_disc_answer_calls() {
        let Ok(path) = std::env::var("PS2_DISC") else { return };
        let mut config = Config::parse(["--headless".to_string(), "--software".to_string()]).unwrap();
        config.disc = Some(path.into());
        let host = Host::open(config, crate::CONTROLLER, crate::WIDTH, crate::HEIGHT).unwrap();
        let program = crate::Program { entry: 0x100_0000, functions: &[], data: vec![] };
        let mut m = Machine::new(program, host).unwrap();
        assert!(m.link.is_some(), "no modules on the disc");

        send(&mut m, None, 0x8000_0002, 0, &[RECEIVE]);
        send(&mut m, None, 0x8000_0002, 1, &[]);
        // The other end says that calls may be made.
        packet(&mut m, 0x8000_0001);

        // LoadModule of the module loader.
        let (server, buffer) = bind(&mut m, 0x8000_0006);
        for name in ["SIO2MAN", "PADMAN", "LIBSD", "SDRDRV"] {
            let mut arguments = vec![0; 512];
            let file = format!("cdrom0:\\MODULES\\{name}.IRX;1");
            arguments[8..8 + file.len()].copy_from_slice(file.as_bytes());
            // Number, sizes, where the result goes, and the server.
            send(
                &mut m,
                Some((buffer, &arguments)),
                0x8000_000a,
                0,
                &[1, PACKET, 2, 3, 0, 512, DATA + 0x800, 16, 1, server],
            );
            packet(&mut m, 0x8000_0008);
            let id = m.load32(DATA + 0x800) as i32;
            assert!(id > 0, "{name} was not loaded: {id}");
        }
        // The pad manager and the sound driver serve now.
        bind(&mut m, 0x8000_0100);
        bind(&mut m, 0x8000_0701);

        // Restart it, as games do, and go through the same again.
        send(&mut m, None, 0x8000_0003, 0, &[0, 0]);
        m.set_sif_register(4, 0x1_0000 | 0x2_0000);
        let mut rounds = 0;
        while m.sif_register(4) & 0x4_0000 == 0 {
            m.now += 100_000;
            m.link_tick();
            rounds += 1;
            if rounds >= 20_000 {
                let s = &m.link.as_ref().unwrap().sub;
                panic!(
                    "it did not come up again: booted {}, to start {:?}, smflg {:#x}, {}",
                    s.booted(),
                    s.waiting(),
                    s.hw.smflg,
                    s.describe()
                );
            }
        }
        send(&mut m, None, 0x8000_0002, 0, &[RECEIVE]);
        send(&mut m, None, 0x8000_0002, 1, &[]);
        packet(&mut m, 0x8000_0001);
        bind(&mut m, 0x8000_0006);
        assert!(!m.link.as_ref().unwrap().sub.stopped);
    }
}
