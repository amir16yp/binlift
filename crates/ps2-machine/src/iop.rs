//! The second processor (IOP), as far as programs see it: a link (SIF) over
//! which they boot it, send it commands and call its services. The services
//! are provided here rather than by running the IOP's modules.
//!
//! Layouts and numbers are those of ps2sdk.

use crate::machine::{Machine, CLOCK};
use crate::memcard::Cards;
use crate::spu2::Spu2;
use lift_runtime::sound::{Sample, RATE};
use lift_runtime::{Button, Input};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

pub(crate) type Disc = lift_ps1::disc::Disc<BufReader<File>>;

const SIZE: usize = 2 << 20;
/// Where commands are received.
const COMMANDS: u32 = 0x1000;
/// Descriptions of the servers, which clients only hand back.
const SERVERS: u32 = 0x2000;
/// What `sceSifAllocIopHeap` gives out.
const HEAP: u32 = 0x4_0000;
/// The buffers that arguments of calls are sent to, one for each server.
const BUFFERS: u32 = 0x10_0000;
const BUFFER: u32 = 0x8000;

/// Flags of the register that says how far the IOP has started.
const STARTED: u32 = 0x7_0000;

const RPC_END: u32 = 0x8000_0008;
const RPC_BIND: u32 = 0x8000_0009;
const RPC_CALL: u32 = 0x8000_000a;
const RPC_DATA: u32 = 0x8000_000c;

/// The command that completes a call on a file.
const FILE_DONE: u32 = 0x8000_0011;

/// The DMA channel from the IOP, in the status of the controller.
const SIF0: u32 = 5;
/// Cycles that the IOP takes to answer.
const ANSWER: u64 = 20_000;

/// Something on its way to the program.
struct Delivery {
    at: u64,
    /// Data, and where in the program's memory it goes.
    writes: Vec<(u32, Vec<u8>)>,
    packet: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Open {
    sector: u32,
    size: u32,
    position: u32,
}

pub(crate) struct Iop {
    pub ram: Box<[u8]>,
    pub disc: Option<Disc>,
    registers: HashMap<u32, u32>,
    flags: u32,
    reboot_at: Option<u64>,
    /// The program's buffer for commands to it.
    receive: u32,
    queue: VecDeque<Delivery>,
    /// Numbers of the services that were asked for.
    servers: Vec<u32>,
    heap: u32,
    modules: u32,
    files: Vec<Option<Open>>,
    /// Entries of the directories being read, and the next of each.
    directories: Vec<Option<(Vec<(String, u32, bool)>, usize)>>,
    /// Where completions of file calls are written.
    completions: u32,
    /// The next sector of a stream.
    stream: u32,
    pads: [u32; 2],
    pad_frame: u32,
    pub input: [Input; 2],
    pub cards: Cards,
    spu: Spu2,
    /// Samples owed, in parts of the pictures of a second.
    owed: f64,
    reported: u32,
}

pub(crate) fn open_disc(path: &Path) -> Result<Disc, String> {
    let fail = |e: std::io::Error| format!("cannot read the disc {}: {e}", path.display());
    lift_ps1::disc::Disc::open(BufReader::with_capacity(1 << 16, File::open(path).map_err(fail)?)).map_err(fail)
}

impl Iop {
    pub fn new(disc: Option<Disc>) -> Iop {
        Iop {
            ram: vec![0; SIZE].into(),
            disc,
            registers: HashMap::from([(2, COMMANDS)]),
            flags: STARTED,
            reboot_at: None,
            receive: 0,
            queue: VecDeque::new(),
            servers: vec![],
            heap: HEAP,
            modules: 1,
            files: vec![],
            directories: vec![],
            completions: 0,
            stream: 0,
            pads: [0; 2],
            pad_frame: 0,
            input: Default::default(),
            cards: Cards::default(),
            spu: Spu2::new(),
            owed: 0.0,
            reported: 0,
        }
    }

    fn word(&self, at: u32) -> u32 {
        let at = at as usize % (SIZE - 4);
        u32::from_le_bytes(self.ram[at..at + 4].try_into().expect("four bytes"))
    }

    fn string(&self, at: u32, most: u32) -> String {
        let bytes = self.ram.iter().skip(at as usize).take(most as usize);
        bytes.take_while(|&&c| c != 0).map(|&c| c as char).collect()
    }

    fn sectors(&mut self, first: u32, count: u32) -> Vec<u8> {
        let mut out = vec![0; count.min(0x1_0000) as usize * 2048];
        if let Some(disc) = &mut self.disc {
            for (n, to) in out.chunks_exact_mut(2048).enumerate() {
                if let Some(sector) = disc.data(first + n as u32) {
                    to.copy_from_slice(&sector);
                }
            }
        }
        out
    }

    fn find(&mut self, path: &str) -> Option<(u32, u32)> {
        self.disc.as_mut()?.find(path)
    }
}

/// Put  in the first free place and return its number.
fn place<T>(all: &mut Vec<Option<T>>, v: T) -> i32 {
    let n = all.iter().position(Option::is_none).unwrap_or(all.len());
    if n == all.len() {
        all.push(None);
    }
    all[n] = Some(v);
    n as i32
}

/// What a service answers.
#[derive(Default)]
struct Answer {
    result: Vec<u8>,
    /// Other data for the program's memory.
    writes: Vec<(u32, Vec<u8>)>,
    /// Cycles until it is there, beyond the usual.
    takes: u64,
    /// A command of the IOP's own to follow the answer.
    command: Option<(Vec<(u32, Vec<u8>)>, Vec<u32>)>,
}

fn words(all: &[u32]) -> Answer {
    Answer { result: all.iter().flat_map(|w| w.to_le_bytes()).collect(), ..Answer::default() }
}

/// The buttons as a pad reports them, a bit cleared for each one held.
fn buttons(input: Input) -> u16 {
    use Button::*;
    #[rustfmt::skip]
    let order = [
        (Select, 0), (Start, 3), (Up, 4), (Right, 5), (Down, 6), (Left, 7),
        (L2, 8), (R2, 9), (L, 10), (R, 11), (X, 12), (A, 13), (B, 14), (Y, 15),
    ];
    order.into_iter().filter(|(b, _)| input.held(*b)).fold(0xffff, |v, (_, bit)| v & !(1 << bit))
}

impl Machine {
    /// Copy bytes into the program's memory.
    fn write_bytes(&mut self, to: u32, bytes: &[u8]) {
        match self.memory(to, bytes.len()) {
            Some(m) => m.copy_from_slice(bytes),
            None => self.report(format!("a transfer from the IOP to {to:#010x}")),
        }
    }

    fn trace(&mut self, what: impl FnOnce() -> String) {
        if self.host.config.verbose && self.iop.reported < 300 {
            self.iop.reported += 1;
            eprintln!("iop: {}", what());
        }
    }

    pub(crate) fn sif_register(&mut self, n: u32) -> u32 {
        if let Some(v) = self.link_register(n) {
            return v;
        }
        match n {
            4 => self.iop.flags,
            _ => self.iop.registers.get(&n).copied().unwrap_or(0),
        }
    }

    pub(crate) fn set_sif_register(&mut self, n: u32, v: u32) {
        if self.link.is_some() {
            return self.set_link_register(n, v);
        }
        match n {
            // Writing ones to the flags clears them.
            4 => self.iop.flags &= !v,
            _ => {
                self.iop.registers.insert(n, v);
            }
        }
    }

    /// `sceSifSetDma`: transfers of `source, destination, size, mode`.
    pub(crate) fn sif_send(&mut self, list: u32, count: u32) {
        if self.link.is_some() {
            return self.link_send(list, count);
        }
        for n in 0..count.min(64) {
            let [from, to, size] = [0, 4, 8].map(|k| self.load32(list.wrapping_add(16 * n + k)));
            let to = to as usize % SIZE;
            let size = (size as usize).min(SIZE - to);
            for k in 0..size {
                self.iop.ram[to + k] = self.load8(from.wrapping_add(k as u32));
            }
            if to == COMMANDS as usize {
                self.sif_command();
            }
        }
    }

    fn send(&mut self, takes: u64, writes: Vec<(u32, Vec<u8>)>, packet: Vec<u32>) {
        self.sync();
        let at = self.now + ANSWER + takes;
        self.iop.queue.push_back(Delivery { at, writes, packet });
    }

    /// A command has arrived.
    fn sif_command(&mut self) {
        let packet: [u32; 16] = std::array::from_fn(|n| self.iop.word(COMMANDS + 4 * n as u32));
        let [_, _, command, option] = [packet[0], packet[1], packet[2], packet[3]];
        match command {
            // The program's command buffer, or a request to start calls.
            0x8000_0000 => self.iop.receive = packet[4],
            0x8000_0002 if option == 0 => self.iop.receive = packet[4],
            // Say that services may be called: software register 0.
            0x8000_0002 => self.send(0, vec![], vec![24, 0, 0x8000_0001, 0, 0, 1]),
            // Restart, with other modules.
            0x8000_0003 => {
                self.trace(|| "restart".into());
                self.sync();
                self.iop.reboot_at = Some(self.now + CLOCK / 100);
                (self.iop.receive, self.iop.heap) = (0, HEAP);
                self.iop.servers.clear();
                self.iop.queue.clear();
            }
            RPC_BIND => {
                let sid = packet[8];
                let known = self.iop.servers.iter().position(|&s| s == sid);
                let n = known.unwrap_or_else(|| {
                    self.iop.servers.push(sid);
                    self.iop.servers.len() - 1
                }) as u32
                    % 32;
                self.trace(|| format!("bind {sid:#010x}"));
                let reply = [48, 0, RPC_END, 0, packet[4], packet[5], packet[6], packet[7], RPC_BIND];
                let server = [SERVERS + 0x40 * n, BUFFERS + BUFFER * n, 0];
                self.send(0, vec![], reply.into_iter().chain(server).collect());
            }
            RPC_CALL => {
                let [number, sent, receive, wanted] = [packet[8], packet[9], packet[10], packet[11]];
                let n = (packet[13].wrapping_sub(SERVERS) / 0x40) as usize;
                let Some(&sid) = self.iop.servers.get(n) else { return };
                let args = BUFFERS + BUFFER * (n as u32 % 32);
                self.trace(|| format!("call {sid:#010x}.{number:#x}, {sent} bytes, {wanted} wanted"));
                let mut answer = self.service(sid, number, args, sent);
                if wanted != 0 {
                    answer.result.resize(wanted as usize, 0);
                    answer.writes.push((receive, answer.result));
                }
                let reply = vec![48, 0, RPC_END, 0, packet[4], packet[5], packet[6], packet[7], RPC_CALL, 0, 0, 0];
                self.send(answer.takes, answer.writes, reply);
                if let Some((writes, packet)) = answer.command {
                    self.send(answer.takes, writes, packet);
                }
            }
            // Fetch from the IOP's memory.
            RPC_DATA => {
                let [from, to, size] = [packet[8], packet[9], packet[10]];
                let data = self.iop.ram.iter().skip(from as usize).take(size as usize).copied().collect();
                let reply = vec![48, 0, RPC_END, 0, packet[4], packet[5], packet[6], packet[7], RPC_DATA, 0, 0, 0];
                self.send(0, vec![(to, data)], reply);
            }
            _ => self.report(format!("the IOP command {command:#010x}")),
        }
    }

    /// Deliver what is due, one packet at a time.
    pub(crate) fn iop_tick(&mut self) {
        if self.iop.reboot_at.is_some_and(|at| self.now >= at) {
            self.iop.reboot_at = None;
            self.iop.flags = STARTED;
        }
        let Some(next) = self.iop.queue.front() else { return };
        let receive = self.iop.receive;
        // The program clears the size once it has taken a packet.
        if next.at > self.now || receive == 0 || self.hw.dma_pending(SIF0) || self.load8(receive) != 0 {
            return;
        }
        let Some(d) = self.iop.queue.pop_front() else { return };
        for (to, bytes) in d.writes {
            self.write_bytes(to, &bytes);
        }
        let bytes: Vec<u8> = d.packet.iter().flat_map(|w| w.to_le_bytes()).collect();
        self.write_bytes(receive, &bytes);
        self.hw.raise_dma(SIF0);
    }

    /// What the controllers in the running IOP's ports hold.
    pub(crate) fn link_pads(&mut self) {
        let pads = self.iop.input.map(buttons);
        if let Some(link) = &mut self.link {
            link.sub.plug(0, Some(crate::sub::Pad { buttons: pads[0], sticks: [128; 4] }));
        }
    }

    /// Once a picture: tell the program what its pads hold.
    pub(crate) fn iop_vblank(&mut self) {
        self.iop.pad_frame += 1;
        for port in 0..2 {
            let area = self.iop.pads[port];
            if area == 0 {
                continue;
            }
            let mut pad = [0u8; 128];
            let [high, low] = buttons(self.iop.input[port]).to_be_bytes();
            // An analogue pad with its sticks at rest.
            pad[..8].copy_from_slice(&[0, 0x73, low, high, 0x80, 0x80, 0x80, 0x80]);
            pad[80..84].copy_from_slice(&[4, 0, 7, 0]);
            pad[88..92].copy_from_slice(&self.iop.pad_frame.to_le_bytes());
            pad[96..100].copy_from_slice(&32u32.to_le_bytes());
            // Current mode, model, data ready, modes, place in them.
            pad[101..106].copy_from_slice(&[7, 2, 1, 2, 1]);
            // Stable if there is a player, else not connected.
            pad[112] = if port == 0 { 6 } else { 0 };
            for half in 0..2 {
                self.write_bytes(area + 128 * half, &pad);
            }
        }
    }

    fn service(&mut self, sid: u32, number: u32, args: u32, sent: u32) -> Answer {
        let arg = |n: u32| self.iop.word(args + 4 * n);
        match sid {
            // The memory of the IOP.
            0x8000_0003 => match number {
                1 => {
                    let (at, size) = (self.iop.heap, arg(0).next_multiple_of(64));
                    if at + size > BUFFERS {
                        return words(&[0]);
                    }
                    self.iop.heap += size;
                    words(&[at])
                }
                _ => words(&[0]),
            },
            // Loading modules, which are stood in for by the services here.
            0x8000_0006 => {
                if number == 0 {
                    let path = self.iop.string(args + 8, 252);
                    self.trace(|| format!("load {path}"));
                }
                self.iop.modules += 1;
                words(&[self.iop.modules, 0])
            }
            0x8000_0001 => self.file_service(number, args),
            // sceCdInit: done, and the versions of the drivers.
            0x8000_0592 => words(&[1, 0x225, 0x225, 0]),
            // sceCdDiskReady: complete.
            0x8000_059a => words(&[2]),
            0x8000_0593 => self.disc_command(number),
            0x8000_0595 => self.disc_read(number, args),
            0x8000_0597 => self.disc_search(args, sent),
            0x8000_0100 | 0x8000_0101 | 0x8000_010f | 0x8000_011f => self.pad_service(args),
            0x8000_0400 => self.card_service(number, args, sent),
            // Sony's remote control of the sound library.
            0x8000_0701 => self.sound_service(number, args),
            // The power switch.
            0x8000_059c => words(&[1]),
            _ => {
                self.report(format!("the IOP service {sid:#010x}"));
                Answer::default()
            }
        }
    }

    fn card_service(&mut self, number: u32, args: u32, sent: u32) -> Answer {
        // Initialisation: the versions of the two drivers.
        if matches!(number, 0xfe | 0x70) {
            return words(&[0, 0x20e, 0x20e]);
        }
        let data: Vec<u8> = self.iop.ram.iter().skip(args as usize).take(sent as usize).copied().collect();
        let mut cards = std::mem::take(&mut self.iop.cards);
        let mut read = |from: u32, size: usize| self.memory(from, size).map_or(vec![], |m| m.to_vec());
        let (result, mut writes) = cards.call(number, &data, &mut read);
        self.iop.cards = cards;
        writes.retain(|(to, _)| *to != 0);
        self.trace(|| format!("memory card function {number:#x}: {result}"));
        Answer { writes, ..words(&[result as u32]) }
    }

    /// `sceSdRemote`: the function says what, and the words after the first
    /// with what.
    fn sound_service(&mut self, number: u32, args: u32) -> Answer {
        let [a, b, c, d, e] = std::array::from_fn(|n| self.iop.word(args + 4 * (n as u32 + 1)));
        let (entry, core) = (a as u16, a as usize);
        let Iop { spu, ram, .. } = &mut self.iop;
        let result = match number & 0xfff0 {
            0x8000 => {
                spu.reset();
                0
            }
            0x8010 => {
                spu.set_parameter(entry, b as u16);
                0
            }
            0x8020 => spu.parameter(entry) as u32,
            0x8030 => {
                spu.set_switch(entry, b);
                0
            }
            0x8040 => spu.switch(entry),
            0x8050 => {
                spu.set_address(entry, b);
                0
            }
            0x8060 => spu.address(entry),
            0x8070 => {
                spu.set_attribute(entry, b as u16);
                0
            }
            // A transfer of samples: channel, direction, the other processor's
            // address, the chip's, and the size.
            0x80d0 => {
                let (from, size) = (c as usize % SIZE, e as usize);
                let size = size.min(SIZE - from);
                if b & 1 == 0 {
                    spu.write(d, &ram[from..from + size]);
                } else {
                    ram[from..from + size].copy_from_slice(&spu.read(d, size as u32));
                }
                size as u32
            }
            // A stream: channel, mode, address, size, where to start.
            0x80e0 => {
                match b & 3 {
                    0 => spu.stream(core, c % SIZE as u32, d, 0, b & 0x10 != 0),
                    3 => spu.stream(core, c % SIZE as u32, d, e, b & 0x10 != 0),
                    2 => spu.stop(core),
                    // Recording is not offered.
                    _ => {}
                }
                0
            }
            // Transfers are over at once.
            0x80f0 => 1,
            0x8100 => spu.stream_status(core),
            0x8180 => {
                spu.stop(core);
                0
            }
            // Callbacks and effects, which are not provided.
            0x8110..=0x8170 | 0x8190..=0x81b0 | 0x8f10 => 0,
            _ => {
                self.trace(|| format!("sound function {number:#x}"));
                0
            }
        };
        words(&[result])
    }

    /// The sound of one picture.
    pub(crate) fn sound(&mut self, pictures_per_second: f64) -> Vec<Sample> {
        self.iop.owed += RATE as f64 / pictures_per_second;
        let count = self.iop.owed as usize;
        self.iop.owed -= count as f64;
        let Iop { spu, ram, .. } = &mut self.iop;
        (0..count).map(|_| spu.tick(ram)).collect()
    }

    /// Commands of the drive that answer at once.
    fn disc_command(&mut self, number: u32) -> Answer {
        match number {
            // The time: 1 January 2005, noon.
            0x01 => Answer { result: vec![1, 0, 0, 0, 0, 0, 0, 0x12, 0, 1, 1, 5], ..Answer::default() },
            // A DVD of a game, no error, the tray closed, paused.
            0x03 => words(&[0x14]),
            0x04 => words(&[0]),
            0x05 => words(&[1, 0]),
            0x0c => words(&[0x0a]),
            _ => words(&[1, 0]),
        }
    }

    /// Commands of the drive that take a while.
    fn disc_read(&mut self, number: u32, args: u32) -> Answer {
        let arg = |n: u32| self.iop.word(args + 4 * n);
        match number {
            // Read, of a CD or a DVD: sector, count, destination, mode, where to
            // say the rest.
            1 | 3 => {
                let [first, count, to, _, rest] = [0, 1, 2, 3, 4].map(arg);
                let data = self.iop.sectors(first, count);
                let mut writes = vec![(to, data)];
                if rest != 0 {
                    writes.push((rest, vec![0; 16]));
                }
                Answer { writes, takes: count as u64 * 20_000, ..Answer::default() }
            }
            // A stream: sector, count, destination, command, mode.
            9 => {
                let [first, count, to, command] = [0, 1, 2, 3].map(arg);
                match command {
                    1 | 4 => self.iop.stream = first,
                    2 => {
                        let data = self.iop.sectors(self.iop.stream, count);
                        self.iop.stream += count;
                        return Answer { writes: vec![(to, data)], ..words(&[count]) };
                    }
                    6 => return words(&[count]),
                    _ => {}
                }
                words(&[1])
            }
            // The drive is ready.
            0x0e => words(&[2]),
            // Seek, standby, stop and pause.
            _ => words(&[1]),
        }
    }

    /// `sceCdSearchFile`: the name, then where its record goes.
    fn disc_search(&mut self, args: u32, sent: u32) -> Answer {
        let all: Vec<u8> = self.iop.ram.iter().skip(args as usize).take(sent as usize).copied().collect();
        let Some(from) = all.iter().position(|&c| c == b'\\') else { return words(&[0]) };
        let path: String = all[from..].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
        let to = self.iop.word(args + sent.saturating_sub(4));
        let found = self.iop.find(&path);
        self.trace(|| format!("search {path}: {found:?}"));
        let Some((sector, size)) = found else { return words(&[0]) };
        let mut record = [0; 32];
        record[..4].copy_from_slice(&sector.to_le_bytes());
        record[4..8].copy_from_slice(&size.to_le_bytes());
        let name = path.rsplit('\\').next().unwrap_or("").bytes().take(15);
        for (to, c) in record[8..24].iter_mut().zip(name) {
            *to = c;
        }
        Answer { writes: vec![(to, record.to_vec())], ..words(&[1]) }
    }

    /// The files of the disc. Arguments start with the semaphore the caller
    /// waits on and where the result goes: the call itself only says that the
    /// request was taken, and a command says when it is done.
    fn file_service(&mut self, number: u32, args: u32) -> Answer {
        // Initialisation: where completions are written.
        if number == 0xff {
            self.iop.completions = self.iop.word(args);
            return words(&[0, 0]);
        }
        let [semaphore, to, length, first, second, third] = [0, 1, 2, 3, 4, 5].map(|n| self.iop.word(args + 4 * n));
        let mut writes = vec![];
        // What follows the result in the completion.
        let mut rest = vec![0; 16];
        let mut takes = 0;
        let file = self.iop.files.get(first as usize).copied().flatten();
        let failed = -1;
        let result: i32 = match number {
            // open: mode, name.
            0 => {
                let path = self.iop.string(args + 16, 256);
                let found = path.starts_with("cdrom").then(|| self.iop.find(&path)).flatten();
                self.trace(|| format!("open {path}: {found:?}"));
                match found {
                    Some((sector, size)) => place(&mut self.iop.files, Open { sector, size, position: 0 }),
                    None => -2,
                }
            }
            1 => self.iop.files.get_mut(first as usize).and_then(Option::take).map_or(failed, |_| 0),
            // read: file, destination, size.
            2 => match file {
                Some(f) => {
                    let size = third.min(f.size.saturating_sub(f.position));
                    let (start, skip) = (f.sector + f.position / 2048, (f.position % 2048) as usize);
                    let mut data = self.iop.sectors(start, (skip as u32 + size).div_ceil(2048));
                    data.drain(..skip.min(data.len()));
                    data.truncate(size as usize);
                    self.iop.files[first as usize] = Some(Open { position: f.position + size, ..f });
                    writes.push((second, data));
                    takes = size as u64 * 10;
                    size as i32
                }
                None => failed,
            },
            // lseek: file, offset, from where.
            4 => match file {
                Some(f) => {
                    let from = [0, f.position, f.size][third.min(2) as usize];
                    let position = from.saturating_add_signed(second as i32).min(f.size);
                    self.iop.files[first as usize] = Some(Open { position, ..f });
                    position as i32
                }
                None => failed,
            },
            // dopen: name.
            9 => {
                let path = self.iop.string(args + 12, 256);
                let entries = self.iop.disc.as_mut().filter(|_| path.starts_with("cdrom")).and_then(|d| d.list(&path));
                self.trace(|| format!("open directory {path}: {:?} entries", entries.as_ref().map(Vec::len)));
                entries.map_or(-2, |e| place(&mut self.iop.directories, (e, 0)))
            }
            // dclose.
            10 => self.iop.directories.get_mut(first as usize).and_then(Option::take).map_or(failed, |_| 0),
            // dread: directory, where the entry goes.
            11 => match self.iop.directories.get_mut(first as usize).and_then(Option::as_mut) {
                Some((entries, next)) => match entries.get(*next) {
                    Some((name, size, directory)) => {
                        *next += 1;
                        // The pointer, then `mode, attr, size, times..` and the name.
                        rest = vec![0; 4 + 324];
                        rest[..4].copy_from_slice(&second.to_le_bytes());
                        let mode: u32 = if *directory { 0x27 } else { 0x17 };
                        rest[4..8].copy_from_slice(&mode.to_le_bytes());
                        rest[12..16].copy_from_slice(&size.to_le_bytes());
                        for (to, c) in rest[68..323].iter_mut().zip(name.bytes()) {
                            *to = c;
                        }
                        1
                    }
                    None => 0,
                },
                None => failed,
            },
            // getstat: where the description goes, and the name.
            12 => {
                let path = self.iop.string(args + 16, 256);
                match path.starts_with("cdrom").then(|| self.iop.find(&path)).flatten() {
                    Some((_, size)) => {
                        // The pointer, then `mode, attr, size, times..`.
                        rest = vec![0; 4 + 64];
                        rest[..4].copy_from_slice(&first.to_le_bytes());
                        rest[4..8].copy_from_slice(&0x17u32.to_le_bytes());
                        rest[12..16].copy_from_slice(&size.to_le_bytes());
                        0
                    }
                    None => -2,
                }
            }
            // Writing, removing, renaming and formatting: a disc is read only.
            3 | 6..=8 | 13 | 14 | 17 | 20 | 21 | 24 => -30,
            // sync and chdir.
            18 | 19 => 0,
            // lseek64: file, offset, upper half, from where.
            22 => match file {
                Some(f) => {
                    let whence = self.iop.word(args + 24);
                    let from = [0, f.position, f.size][whence.min(2) as usize];
                    let position = from.saturating_add_signed(second as i32).min(f.size);
                    self.iop.files[first as usize] = Some(Open { position, ..f });
                    position as i32
                }
                None => failed,
            },
            // ioctl, drivers and devctl: no device here has any of its own.
            5 | 15 | 16 | 23 | 25 | 26 => -22,
            _ => {
                self.report(format!("file function {number}"));
                failed
            }
        };
        let mut completion: Vec<u8> =
            [semaphore, number, to, length, result as u32].iter().flat_map(|w| w.to_le_bytes()).collect();
        completion.extend(rest);
        let command = (vec![(self.iop.completions, completion)], vec![16, 0, FILE_DONE, 0]);
        Answer { writes, takes, command: Some(command), ..words(&[1]) }
    }

    /// Controllers: a command and its arguments in one buffer, answered in it.
    fn pad_service(&mut self, args: u32) -> Answer {
        let mut reply: [u32; 32] = std::array::from_fn(|n| self.iop.word(args + 4 * n as u32));
        let [command, port] = [reply[0], reply[1]];
        match command {
            // Open: port, slot, and the area that the state is written to.
            0x01 => {
                if let Some(area) = self.iop.pads.get_mut(port as usize) {
                    *area = reply[4];
                }
                (reply[3], reply[5]) = (1, 0);
            }
            // Ports, slots, and the version of the module.
            0x0c => reply[3] = 2,
            0x0d => reply[3] = 1,
            0x12 => reply[3] = 0x0400,
            0x06 => reply[5] = 1,
            _ => reply[3] = 1,
        }
        words(&reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::{Program, RAM};
    use lift_runtime::{Config, Host};

    /// Calls as they arrive: the arguments in the other processor's memory.
    #[test]
    fn calls_reach_the_sound_chip_and_the_cards() {
        let folder = std::env::temp_dir().join(format!("ps2-calls-{}", std::process::id()));
        let mut config = Config::parse(["--headless".to_string()]).unwrap();
        config.save = Some(folder.clone());
        let host = Host::open(config, crate::CONTROLLER, crate::WIDTH, crate::HEIGHT).unwrap();
        let mut m = Machine::new(Program { entry: RAM as u64 / 2, functions: &[], data: vec![] }, host).unwrap();
        let args = BUFFERS;
        let call = |m: &mut Machine, sid: u32, number: u32, words: &[u32]| {
            for (n, w) in words.iter().enumerate() {
                m.iop.ram[args as usize + 4 * n..][..4].copy_from_slice(&w.to_le_bytes());
            }
            let answer = m.service(sid, number, args, 4 * words.len() as u32);
            u32::from_le_bytes(answer.result[..4].try_into().unwrap())
        };
        // Upload samples, and read a setting back.
        m.iop.ram[0x1000..0x1010].fill(0x77);
        assert_eq!(call(&mut m, 0x8000_0701, 0x80d0, &[0, 0, 0, 0x1000, 0x5000, 16]), 16);
        assert_eq!(m.iop.spu.read(0x5000, 2), [0x77, 0x77]);
        call(&mut m, 0x8000_0701, 0x8010, &[0, 0x0200, 0x1234]);
        assert_eq!(call(&mut m, 0x8000_0701, 0x8020, &[0, 0x0200]), 0x1234);
        assert_eq!(m.sound(60.0).len(), 800);
        // The card says that it is new, once.
        assert_eq!(call(&mut m, 0x8000_0400, 0x01, &[0, 0, 0, 0, 0, 0, 0, 0x100]) as i32, -1);
        assert_eq!(call(&mut m, 0x8000_0400, 0x01, &[0, 0, 0, 0, 0, 0, 0, 0x100]), 0);
        let _ = std::fs::remove_dir_all(folder);
    }
}
