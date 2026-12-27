//! The performance display drawn over the picture, turned on in the settings
//! menu. The window draws it, so every guest has it, and screenshots and
//! recordings stay clean.

use crate::font;
use crate::host::Frame;
use std::time::{Duration, Instant};

/// How often the numbers change.
const PERIOD: Duration = Duration::from_millis(500);
/// Pictures narrower than this are enlarged, so that the text fits and stays
/// small beside them.
const MIN_WIDTH: usize = 320;
const LINE: usize = 10;
const TEXT: u32 = 0xe8eaf0;

/// What one frame took.
#[derive(Clone, Copy, Default)]
pub struct Sample {
    /// Spent by the guest, from the last picture to this one.
    pub emulation: Duration,
    /// Spent handing the last picture to the window system.
    pub display: Duration,
    /// Sound waiting to be played, if there is sound.
    pub sound: Option<Duration>,
    /// Instructions the guest interpreted for this frame.
    pub interpreted: u64,
}

/// Sums over the current period.
#[derive(Default)]
struct Sums {
    frames: u32,
    emulation: Duration,
    worst: Duration,
    display: Duration,
    interpreted: u64,
    most_interpreted: u64,
}

pub struct Hud {
    /// Frames per second at full speed.
    target: f64,
    since: Instant,
    sums: Sums,
    lines: Vec<String>,
    pixels: Vec<u32>,
}

impl Hud {
    pub fn new(target: f64, now: Instant) -> Hud {
        Hud { target, since: now, sums: Sums::default(), lines: vec!["measuring...".into()], pixels: vec![] }
    }

    /// Forget the current period, after a pause.
    pub fn restart(&mut self, now: Instant) {
        self.since = now;
        self.sums = Sums::default();
    }

    /// Count a frame.
    pub fn add(&mut self, now: Instant, frame: Sample) {
        let s = &mut self.sums;
        s.frames += 1;
        s.emulation += frame.emulation;
        s.worst = s.worst.max(frame.emulation);
        s.display += frame.display;
        s.interpreted += frame.interpreted;
        s.most_interpreted = s.most_interpreted.max(frame.interpreted);
        let elapsed = now.saturating_duration_since(self.since);
        if elapsed < PERIOD {
            return;
        }
        let fps = f64::from(s.frames) / elapsed.as_secs_f64();
        let ms = |total: Duration, n: u32| total.as_secs_f64() * 1000.0 / f64::from(n);
        let emulation = ms(s.emulation, s.frames);
        self.lines = vec![
            format!("FPS {fps:.1} / {:.1}", self.target),
            format!("Speed {:.0}%", 100.0 * fps / self.target),
            format!("Emu {emulation:.1} ms (max {:.1})", ms(s.worst, 1)),
            format!("Load {:.0}%", emulation * self.target / 10.0),
            format!("Display {:.1} ms", ms(s.display, s.frames)),
            format!("Interp {:.0}/frame (max {})", s.interpreted as f64 / f64::from(s.frames), s.most_interpreted),
        ];
        if let Some(sound) = frame.sound {
            self.lines.push(format!("Sound {} ms", sound.as_millis()));
        }
        self.restart(now);
    }

    /// The picture with the numbers in its top left corner.
    pub fn draw(&mut self, f: Frame) -> Frame<'_> {
        let zoom = MIN_WIDTH.div_ceil(f.width.max(1)).max(1);
        let (width, height) = (f.width * zoom, f.height * zoom);
        self.pixels.clear();
        self.pixels.reserve(width * height);
        for row in f.pixels.chunks_exact(f.width.max(1)).take(f.height) {
            let start = self.pixels.len();
            self.pixels.extend(row.iter().flat_map(|&p| std::iter::repeat_n(p, zoom)));
            for _ in 1..zoom {
                self.pixels.extend_from_within(start..start + width);
            }
        }
        // Larger text on large pictures.
        let scale = (width / 480).max(1);
        let longest = self.lines.iter().map(String::len).max().unwrap_or(0);
        let right = ((longest * font::ADVANCE + 6) * scale).min(width);
        let bottom = ((self.lines.len() * LINE + 4) * scale).min(height);
        for y in 0..bottom {
            for p in &mut self.pixels[y * width..y * width + right] {
                *p = (*p >> 2) & 0x3f3f3f;
            }
        }
        for (line, text) in self.lines.iter().enumerate() {
            for (x, y) in font::pixels(text) {
                let (x, y) = ((x + 3) * scale, (y + line * LINE + 3) * scale);
                for y in y..(y + scale).min(height) {
                    for x in x..(x + scale).min(width) {
                        self.pixels[y * width + x] = TEXT;
                    }
                }
            }
        }
        Frame { width, height, pixels: &self.pixels }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_averages_of_a_period() {
        let start = Instant::now();
        let mut hud = Hud::new(60.0, start);
        let ms = Duration::from_millis;
        let frame = Sample { emulation: ms(5), display: ms(1), sound: Some(ms(40)), interpreted: 100 };
        for n in 1..=15 {
            let (emulation, interpreted) = if n == 3 { (ms(20), 1600) } else { (ms(5), 100) };
            hud.add(start + ms(n * 1000 / 30), Sample { emulation, interpreted, ..frame });
        }
        assert_eq!(
            hud.lines,
            [
                "FPS 30.0 / 60.0",
                "Speed 50%",
                "Emu 6.0 ms (max 20.0)",
                "Load 36%",
                "Display 1.0 ms",
                "Interp 200/frame (max 1600)",
                "Sound 40 ms"
            ]
        );
    }

    #[test]
    fn small_pictures_are_enlarged() {
        let mut hud = Hud::new(60.0, Instant::now());
        let mut pixels = vec![0x808080; 160 * 144];
        *pixels.last_mut().unwrap() = 0x123456;
        let out = hud.draw(Frame { width: 160, height: 144, pixels: &pixels });
        assert_eq!((out.width, out.height, out.pixels.len()), (320, 288, 320 * 288));
        assert_eq!(out.pixels[0], 0x202020, "darkened behind the text");
        assert_eq!(out.pixels[286 * 320 + 318..][..2], [0x123456; 2]);
        assert!(out.pixels.contains(&TEXT));
    }

    #[test]
    fn any_size_is_safe() {
        let mut hud = Hud::new(60.0, Instant::now());
        for (width, height) in [(1, 1), (321, 3), (1920, 1080)] {
            let pixels = vec![0; width * height];
            let out = hud.draw(Frame { width, height, pixels: &pixels });
            assert_eq!(out.pixels.len(), out.width * out.height);
        }
    }
}
