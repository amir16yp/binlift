//! The NTSC colours all three consoles share: a hue in the high digit and a
//! brightness in the low one. The hues are evenly spaced phases of the colour
//! signal, starting at that of the colour burst.

use std::sync::OnceLock;

pub fn rgb(colour: u8) -> u32 {
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|c| compute(c as u8)))[colour as usize]
}

fn compute(colour: u8) -> u32 {
    let (hue, light) = (colour >> 4, colour & 15);
    let y = light as f64 / 15.0 * 0.92 + if hue == 0 { 0.0 } else { 0.08 };
    let saturation = if hue == 0 { 0.0 } else { 0.2 };
    let phase = (180.0 - 25.7 * (hue as f64 - 1.0)).to_radians();
    let (u, v) = (saturation * phase.cos(), saturation * phase.sin());
    let channel = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
    channel(y + 1.14 * v) << 16 | channel(y - 0.395 * u - 0.581 * v) << 8 | channel(y + 2.032 * u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hues() {
        let split = |c| (rgb(c) >> 16 & 255, rgb(c) >> 8 & 255, rgb(c) & 255);
        assert_eq!((rgb(0), split(0x0f)), (0, (235, 235, 235)));
        let (r, g, b) = split(0x46);
        assert!(r > g && r > b, "4 is red");
        let (r, g, b) = split(0x86);
        assert!(b > r && b > g, "8 is blue");
        let (r, g, b) = split(0xc6);
        assert!(g > r && g > b, "12 is green");
    }
}
