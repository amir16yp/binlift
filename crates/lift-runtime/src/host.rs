//! Display and input, independent of guest and graphics library.

use std::io::Write;
use std::path::{Path, PathBuf};

/// A finished picture: `width * height` pixels, `0x00RRGGBB`, top row first.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a [u32],
}

/// Buttons of an abstract controller. Guests map them to their own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    L,
    R,
    Start,
    Select,
}

impl Button {
    pub const ALL: [Button; 12] = {
        use Button::*;
        [Up, Down, Left, Right, A, B, X, Y, L, R, Start, Select]
    };

    fn parse(s: &str) -> Option<Button> {
        Self::ALL.into_iter().find(|b| format!("{b:?}").eq_ignore_ascii_case(s))
    }
}

/// The buttons currently held.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Input(u32);

impl Input {
    pub fn press(&mut self, b: Button) {
        self.0 |= 1 << b as u32;
    }
    pub fn held(self, b: Button) -> bool {
        self.0 >> b as u32 & 1 != 0
    }
}

/// A graphics and input library.
pub trait Backend {
    /// Show a frame, wait until the next one is due, and report the input.
    /// `None` means the user asked to quit.
    fn present(&mut self, frame: Frame) -> Option<Input>;
}

/// Runs at full speed without a window.
pub struct Headless;

impl Backend for Headless {
    fn present(&mut self, _: Frame) -> Option<Input> {
        Some(Input::default())
    }
}

/// Command-line options every recompiled program accepts.
#[derive(Clone, Debug, Default)]
pub struct Config {
    pub title: String,
    pub fps: f64,
    pub headless: bool,
    /// Quit after this many frames.
    pub frames: Option<u64>,
    /// Write the last frame here as a binary PPM.
    pub screenshot: Option<PathBuf>,
    /// Buttons held from the given frame on, for scripted runs.
    pub hold: Vec<(u64, Button)>,
    /// Where the guest keeps its save data.
    pub save: Option<PathBuf>,
    pub verbose: bool,
}

pub const USAGE: &str = "options:
  --headless           run without a window, as fast as possible
  --frames N           quit after N frames
  --screenshot FILE    write the final frame as a PPM image
  --hold BUTTON[@N]    hold a button (from frame N on)
  --save FILE          save data file
  --verbose            report runtime diagnostics";

impl Config {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Config, String> {
        let mut c = Config::default();
        let mut args = args.into_iter();
        while let Some(a) = args.next() {
            let mut value = || args.next().ok_or(format!("{a} needs a value"));
            match a.as_str() {
                "--headless" => c.headless = true,
                "--verbose" => c.verbose = true,
                "--frames" => c.frames = Some(value()?.parse().map_err(|_| "--frames needs a number")?),
                "--screenshot" => c.screenshot = Some(value()?.into()),
                "--save" => c.save = Some(value()?.into()),
                "--hold" => {
                    let v = value()?;
                    let (name, from) = v.split_once('@').unwrap_or((&v, "0"));
                    let button = Button::parse(name).ok_or(format!("unknown button {name}"))?;
                    c.hold.push((from.parse().map_err(|_| "--hold expects BUTTON@FRAME")?, button));
                }
                _ => return Err(format!("unknown option {a}\n{USAGE}")),
            }
        }
        Ok(c)
    }
}

/// What a guest machine talks to.
pub struct Host {
    pub config: Config,
    backend: Box<dyn Backend>,
    pub frame: u64,
}

impl Host {
    /// Pick a backend: a window unless headless or built without one.
    pub fn open(config: Config, width: usize, height: usize) -> Result<Host, String> {
        #[cfg(feature = "minifb")]
        if !config.headless {
            let window = crate::Window::open(&config.title, width, height, config.fps)?;
            return Ok(Host::with_backend(config, Box::new(window)));
        }
        let _ = (width, height);
        Ok(Host::with_backend(config, Box::new(Headless)))
    }

    pub fn with_backend(config: Config, backend: Box<dyn Backend>) -> Host {
        Host { config, backend, frame: 0 }
    }

    /// Called by the guest once per frame. `None` tells it to stop.
    pub fn present(&mut self, frame: Frame) -> Option<Input> {
        let input = self.backend.present(frame);
        self.frame += 1;
        let done = input.is_none() || self.config.frames.is_some_and(|n| self.frame >= n);
        if done {
            if let Some(p) = &self.config.screenshot {
                if let Err(e) = write_ppm(p, frame) {
                    eprintln!("cannot write {}: {e}", p.display());
                }
            }
            return None;
        }
        let mut input = input?;
        for &(from, b) in &self.config.hold {
            if self.frame >= from {
                input.press(b);
            }
        }
        Some(input)
    }
}

fn write_ppm(path: &Path, f: Frame) -> std::io::Result<()> {
    let mut out = format!("P6\n{} {}\n255\n", f.width, f.height).into_bytes();
    out.extend(f.pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]));
    std::fs::File::create(path)?.write_all(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripted_input_and_frame_limit() {
        let args = ["--frames", "3", "--hold", "start@2"].map(String::from);
        let mut h = Host::with_backend(Config::parse(args).unwrap(), Box::new(Headless));
        let f = Frame { width: 1, height: 1, pixels: &[0] };
        assert!(!h.present(f).unwrap().held(Button::Start));
        assert!(h.present(f).unwrap().held(Button::Start));
        assert_eq!(h.present(f), None);
        assert!(Config::parse(["--hold".to_string(), "banana".to_string()]).is_err());
    }
}
