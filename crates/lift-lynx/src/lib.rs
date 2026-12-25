//! Atari Lynx support for the lifter.
//!
//! The Lynx reads its cartridge like a tape. The console's firmware decrypts a
//! small loader from its beginning, and programs load everything else by
//! themselves, wherever they like and as often as they like. So a file does not
//! say where its code will be. [`LynxRom`] provides only the file; `binlift`
//! runs the program for a while to see what it loads, and adds that as further
//! segments. See [`CODE_BANKS`] for how they are laid out.
//!
//! The firmware itself is not needed: [`Cartridge::boot`] does what it does.

mod decrypt;

use lift_core::*;
use std::ops::Range;

/// The file. Not visible to the CPU.
pub const FILE: u64 = 0x1000_0000;

/// Image addresses (32 bits, little-endian) of bytes that the program changes
/// although they are part of its code. They are never lifted.
pub const PATCHED: u64 = 0x2000_0000;

/// Bank 0 is memory with unknown contents. Each bank from 1 up to and including
/// this one is the whole memory at a time when it held certain code. A bank
/// counts as mapped while all lifted code in it is unchanged.
pub const CODE_BANKS: usize = 32;

/// Whether the console has to be turned to look at the picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rotation {
    None,
    Left,
    Right,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cartridge {
    /// A dump of the cartridge.
    Rom {
        title: String,
        rotation: Rotation,
        /// The two chips and the size of their pages.
        banks: [(Vec<u8>, usize); 2],
    },
    /// A program that a development tool would send to RAM.
    Program { address: u16, bytes: Vec<u8> },
}

/// What is in memory when the first instruction runs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Boot {
    pub address: u16,
    pub bytes: Vec<u8>,
    /// How much of the first page has been read.
    pub consumed: usize,
}

fn word(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes([b[at], b[at + 1]]) as usize
}

impl Cartridge {
    pub fn parse(file: &[u8]) -> Result<Cartridge, String> {
        if file.starts_with(b"LYNX") && file.len() > 64 {
            let sizes = [4, 6].map(|at| word(file, at));
            // The page number has eight bits, and the position in it eleven.
            if sizes.iter().any(|s| *s != 0 && (!s.is_power_of_two() || *s > 2048)) || sizes[0] == 0 {
                return Err(format!("unexpected page sizes {sizes:?}"));
            }
            let (first, second) = file[64..].split_at((file.len() - 64).min(sizes[0] * 256));
            let title = file[10..42].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>();
            let rotation = match file[58] {
                1 => Rotation::Left,
                2 => Rotation::Right,
                _ => Rotation::None,
            };
            let banks = [(first.to_vec(), sizes[0]), (second.to_vec(), sizes[1])];
            return Ok(Cartridge::Rom { title: title.trim().into(), rotation, banks });
        }
        if file.get(6..10) == Some(b"BS93") && file.len() > 10 {
            // Big-endian, unlike everything else.
            let address = u16::from_be_bytes([file[2], file[3]]);
            let bytes = file[10..].to_vec();
            if address as usize + bytes.len() > 0x1_0000 {
                return Err("the program does not fit into memory".into());
            }
            return Ok(Cartridge::Program { address, bytes });
        }
        // A plain dump. Its size gives that of the pages.
        if file.len() >= 0x8000
            && file.len().is_power_of_two()
            && file.len() <= 0x8_0000
            && decrypt::loader(file).is_some()
        {
            let banks = [(file.to_vec(), file.len() / 256), (vec![], 0)];
            return Ok(Cartridge::Rom { title: String::new(), rotation: Rotation::None, banks });
        }
        Err("not a Lynx program".into())
    }

    /// What the firmware leaves behind.
    pub fn boot(&self) -> Result<Boot, String> {
        match self {
            Cartridge::Program { address, bytes } => Ok(Boot { address: *address, bytes: bytes.clone(), consumed: 0 }),
            Cartridge::Rom { banks, .. } => {
                let (bytes, consumed) = decrypt::loader(&banks[0].0).ok_or("the cartridge has no valid loader")?;
                Ok(Boot { address: 0x200, bytes, consumed })
            }
        }
    }
}

pub struct LynxRom;

impl BinaryFormat for LynxRom {
    fn detect(&self, file: &[u8]) -> Option<Detection> {
        let cart = Cartridge::parse(file).ok()?;
        let evidence = match cart {
            Cartridge::Rom { .. } if file.starts_with(b"LYNX") => "LNX header",
            Cartridge::Rom { .. } => "encrypted loader",
            Cartridge::Program { .. } => "BS93 header",
        };
        Some(Detection {
            format: "Atari Lynx ROM",
            isa: Isa::Wdc65sc02,
            confidence: 95,
            evidence: vec![evidence.into()],
        })
    }

    fn load(&self, file: &[u8]) -> Result<Image, String> {
        let cart = Cartridge::parse(file)?;
        let boot = cart.boot()?;
        let title = if let Cartridge::Rom { title, .. } = cart { title } else { String::new() };
        Ok(Image {
            format: "Atari Lynx ROM",
            isa: Isa::Wdc65sc02,
            platform: PlatformId::Lynx,
            title,
            segments: vec![Segment {
                name: "file".into(),
                addr: FILE,
                bytes: file.to_vec(),
                executable: false,
                read_only: true,
            }],
            volatile: vec![],
            banking: Some(Banking {
                windows: vec![Window { range: 0..0x1_0000, fixed: None, usual: None }],
                canonical: |a| a,
                switch: None,
            }),
            entry: CodeAddr::new(boot.address as u64, 0),
            functions: vec![],
        })
    }
}

pub struct Lynx;

impl Platform for Lynx {
    /// The 6502 backend counts cycles itself.
    fn cycles(&self, _: CodeAddr, _: u32) -> u32 {
        0
    }
    fn extract_assets(&self, _: &Image, _: &[Range<u64>]) -> Vec<Asset> {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_of_files() {
        let mut lnx = b"LYNX\x00\x02\x00\x01\x01\x00Some Game".to_vec();
        lnx.resize(64, 0);
        lnx[58] = 1;
        lnx.extend(vec![7; 0x2_0000 + 5]);
        let Cartridge::Rom { title, rotation, banks } = Cartridge::parse(&lnx).unwrap() else { panic!() };
        assert_eq!((title.as_str(), rotation), ("Some Game", Rotation::Left));
        assert_eq!((banks[0].0.len(), banks[0].1, banks[1].0.len(), banks[1].1), (0x2_0000, 512, 5, 256));
        assert!(LynxRom.load(&lnx).unwrap_err().contains("loader"));

        let program = b"\x80\x08\x04\x00\x00\x0dBS93\xea\xea\xea";
        let boot = Cartridge::parse(program).unwrap().boot().unwrap();
        assert_eq!((boot.address, boot.bytes.len()), (0x400, 3));
        assert!(LynxRom.detect(b"NES\x1a").is_none());
        assert!(LynxRom.detect(&vec![0xff; 0x2_0000]).is_none());
        let mut plain = vec![0; 0x2_0000];
        plain[..52].copy_from_slice(&decrypt::LOADER);
        assert_eq!(LynxRom.detect(&plain).unwrap().evidence, ["encrypted loader"]);
    }
}
