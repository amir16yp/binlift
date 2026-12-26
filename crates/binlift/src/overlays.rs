//! Lifting the code that a program loads while it runs, where it can be found
//! in the file.

use lift_analysis::{discover, Options};
use lift_core::{Architecture, CodeAddr, Image, Platform, PlatformId, Program, Segment};

/// Code that is in memory only at times, with the image it was lifted from.
pub struct Overlay {
    pub image: Image,
    pub program: Program,
}

/// Find the pieces and lift each. Adds to the image what the runtime needs to
/// know about them, and to the options the functions of the program itself.
pub fn add(image: &mut Image, arch: &dyn Architecture, platform: &dyn Platform, options: &mut Options) -> Vec<Overlay> {
    if image.platform != PlatformId::N64 {
        return vec![];
    }
    let Some(rom) = image.segment(lift_n64::ROM).map(|s| s.bytes.clone()) else { return vec![] };
    let code = lift_n64::overlays::find(&rom);
    let at = |a: u32| CodeAddr::new(a as u64, 0);
    options.entries.extend(code.boot.iter().map(|&a| at(a)));

    let mut table = vec![];
    let mut out = vec![];
    for (number, piece) in code.pieces.iter().enumerate() {
        let segment = Segment {
            name: format!("overlay{}", number + 1),
            addr: piece.ram as u64,
            bytes: rom[piece.rom..piece.rom + piece.len].to_vec(),
            executable: true,
            read_only: false,
        };
        let entry = at(piece.functions.first().copied().unwrap_or(piece.ram));
        let part = Image { segments: vec![segment], entry, functions: vec![], ..image.clone() };
        let mut options = options.clone();
        options.entries = piece.functions.iter().map(|&a| at(a)).collect();
        let program = discover(arch, platform, &part, &options);
        table.extend([piece.ram, piece.rom as u32, piece.len as u32].iter().flat_map(|w| w.to_le_bytes()));
        out.push(Overlay { image: part, program });
    }
    if !table.is_empty() {
        image.segments.push(Segment {
            name: "overlays".into(),
            addr: lift_n64::overlays::TABLE,
            bytes: table,
            executable: false,
            read_only: true,
        });
    }
    out
}
