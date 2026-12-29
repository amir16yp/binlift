//! Display, sound and input, independent of guest and graphics library.

use crate::settings::Controller;
use crate::sound::{Sample, Wav};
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
    /// A second pair of shoulder buttons.
    L2,
    R2,
}

impl Button {
    pub const ALL: [Button; 14] = {
        use Button::*;
        [Up, Down, Left, Right, A, B, X, Y, L, R, Start, Select, L2, R2]
    };

    fn parse(s: &str) -> Option<Button> {
        Self::ALL.into_iter().find(|b| format!("{b:?}").eq_ignore_ascii_case(s))
    }
}

/// The buttons a player currently holds.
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

/// The most players any guest platform has.
pub const MAX_PLAYERS: usize = 4;

/// The input of each player. Those a platform does not have hold nothing.
pub type Inputs = [Input; MAX_PLAYERS];

/// Where the host's mouse points, for guests that have one.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Pointer {
    /// How far across the picture and down it is, from 0 to 1.
    pub x: f32,
    pub y: f32,
    pub left: bool,
    pub right: bool,
}

/// A graphics, sound and input library.
pub trait Backend {
    /// Show a frame, wait until the next one is due, and report the input.
    /// `None` means the user asked to quit.
    fn present(&mut self, frame: Frame) -> Option<Inputs>;
    /// Queue the sound of a frame, at [`crate::sound::RATE`]. Must not wait
    /// until it has been played.
    fn play(&mut self, _samples: &[Sample]) {}
    /// How many instructions the guest has had to interpret since it started,
    /// for want of lifted code. Told before each frame.
    fn interpreted(&mut self, _total: u64) {}
    /// The guest has a mouse, so its pointer takes the place of the host's.
    fn use_pointer(&mut self) {}
    /// Where the host's mouse is, once that is known. Beside the picture it is
    /// at the nearest edge.
    fn pointer(&mut self) -> Option<Pointer> {
        None
    }
}

/// Runs at full speed without a window.
pub struct Headless;

impl Backend for Headless {
    fn present(&mut self, _: Frame) -> Option<Inputs> {
        Some(Inputs::default())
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
    /// Record the sound here.
    pub wav: Option<PathBuf>,
    /// Do not play the sound.
    pub mute: bool,
    /// Buttons held from the given frame on by a player (counted from 0), for
    /// scripted runs.
    pub hold: Vec<(u64, usize, Button)>,
    /// The same for a mouse: where it points from the given frame on.
    pub points: Vec<(u64, Pointer)>,
    /// Where the guest keeps its save data.
    pub save: Option<PathBuf>,
    /// Disc image, for guests that read one.
    pub disc: Option<PathBuf>,
    /// Settings file; by default `settings.json` next to the program.
    pub settings: Option<PathBuf>,
    /// Start in the settings menu.
    pub configure: bool,
    /// Optional hardware, by names that depend on the console.
    pub with: Vec<String>,
    /// Draw on the processor even with a graphics card.
    pub software: bool,
    /// Draw on the graphics card also where that is not the default, because
    /// it gains nothing there.
    pub hardware: bool,
    /// How many consoles to connect to each other, if more than one.
    pub link: usize,
    pub verbose: bool,
}

pub const USAGE: &str = "options:
  --headless           run without a window, as fast as possible
  --frames N           quit after N frames
  --screenshot FILE    write the final frame as a PPM image
  --wav FILE           record the sound
  --mute               do not play the sound
  --hold [P:]BUTTON[@N]
                       hold a button (as player P, from frame N on)
  --point X,Y[,left][,right][@N]
                       point the mouse at this place, in percent of the picture,
                       and hold its buttons (from frame N on)
  --save FILE          save data file
  --disc FILE          disc image (.bin or .iso), for disc based games
  --settings FILE      settings file, instead of settings.json next to the program
  --configure          start in the settings menu
  --with NAME          add or select hardware; a wrong name lists what there is
  --software           draw without the graphics card
  --hardware           draw Game Boy, GBA and Master System pictures on the card
  --link N             connect N consoles by cable, one for each player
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
                "--software" => c.software = true,
                "--hardware" => c.hardware = true,
                "--frames" => c.frames = Some(value()?.parse().map_err(|_| "--frames needs a number")?),
                "--screenshot" => c.screenshot = Some(value()?.into()),
                "--wav" => c.wav = Some(value()?.into()),
                "--mute" => c.mute = true,
                "--save" => c.save = Some(value()?.into()),
                "--disc" => c.disc = Some(value()?.into()),
                "--settings" => c.settings = Some(value()?.into()),
                "--configure" => c.configure = true,
                "--with" => c.with.push(value()?),
                "--link" => {
                    let n = value()?.parse().ok().filter(|n| (2..=MAX_PLAYERS).contains(n));
                    c.link = n.ok_or(format!("--link needs a number from 2 to {MAX_PLAYERS}"))?;
                }
                "--hold" => {
                    let v = value()?;
                    let (name, from) = v.split_once('@').unwrap_or((&v, "0"));
                    let (player, name) = name.split_once(':').unwrap_or(("1", name));
                    let player = player.parse().ok().filter(|p| (1..=MAX_PLAYERS).contains(p));
                    let player = player.ok_or(format!("--hold expects a player from 1 to {MAX_PLAYERS}"))?;
                    let button = Button::parse(name).ok_or(format!("unknown button {name}"))?;
                    c.hold.push((from.parse().map_err(|_| "--hold expects BUTTON@FRAME")?, player - 1, button));
                }
                "--point" => {
                    let v = value()?;
                    let wrong = || "--point expects X,Y[,left][,right][@FRAME]".to_string();
                    let (what, from) = v.split_once('@').unwrap_or((&v, "0"));
                    let mut parts = what.split(',');
                    let mut place = || Some(parts.next()?.parse::<f32>().ok()?.clamp(0.0, 100.0) / 100.0);
                    let (x, y) = place().zip(place()).ok_or_else(wrong)?;
                    let mut p = Pointer { x, y, ..Pointer::default() };
                    for button in parts {
                        match button {
                            "left" => p.left = true,
                            "right" => p.right = true,
                            _ => return Err(wrong()),
                        }
                    }
                    c.points.push((from.parse().map_err(|_| wrong())?, p));
                }
                _ => return Err(format!("unknown option {a}\n{USAGE}")),
            }
        }
        // There is no way to the graphics card from here.
        c.software |= cfg!(any(target_arch = "wasm32", not(feature = "wgpu")));
        Ok(c)
    }
}

/// What a guest machine talks to.
pub struct Host {
    pub config: Config,
    backend: Box<dyn Backend>,
    pub frame: u64,
    wav: Option<Wav>,
}

impl Host {
    /// Pick a backend: a window unless headless or built without one.
    pub fn open(config: Config, controller: Controller, width: usize, height: usize) -> Result<Host, String> {
        #[cfg(target_arch = "wasm32")]
        if !config.headless {
            let _ = (width, height);
            let web = crate::web::Web::open(config.fps, &controller);
            return Ok(Host::with_backend(config, Box::new(web)));
        }
        #[cfg(all(feature = "windowed", not(target_arch = "wasm32")))]
        if !config.headless {
            let beside = || std::env::current_exe().unwrap_or_default().with_file_name("settings.json");
            let path = config.settings.clone().unwrap_or_else(beside);
            let window = crate::Window::open(&config, path, controller, width, height)?;
            return Ok(Host::with_backend(config, Box::new(window)));
        }
        let _ = (controller, width, height);
        Ok(Host::with_backend(config, Box::new(Headless)))
    }

    pub fn with_backend(config: Config, backend: Box<dyn Backend>) -> Host {
        let wav = config.wav.as_ref().and_then(|p| {
            let created = Wav::create(p);
            created.map_err(|e| eprintln!("cannot write {}: {e}", p.display())).ok()
        });
        Host { config, backend, frame: 0, wav }
    }

    /// Called by the guest after each frame, with the sound since the last.
    pub fn play(&mut self, samples: &[Sample]) {
        if let Some(Err(e)) = self.wav.as_mut().map(|w| w.write(samples)) {
            eprintln!("cannot record the sound: {e}");
            self.wav = None;
        }
        if !self.config.mute {
            self.backend.play(samples);
        }
    }

    /// Called by the guest before [`Host::present`]; see
    /// [`Backend::interpreted`].
    pub fn interpreted(&mut self, total: u64) {
        self.backend.interpreted(total);
    }

    /// Called by a guest that has a mouse; see [`Backend::use_pointer`].
    pub fn use_pointer(&mut self) {
        self.backend.use_pointer();
    }

    /// Where the mouse points as of the last frame.
    pub fn pointer(&mut self) -> Option<Pointer> {
        let scripted = self.config.points.iter().filter(|p| self.frame >= p.0).max_by_key(|p| p.0);
        scripted.map(|p| p.1).or_else(|| self.backend.pointer())
    }

    /// Called by the guest once per frame. `None` tells it to stop.
    pub fn present(&mut self, frame: Frame) -> Option<Inputs> {
        let inputs = self.backend.present(frame);
        self.frame += 1;
        let done = inputs.is_none() || self.config.frames.is_some_and(|n| self.frame >= n);
        if done {
            if let Some(p) = &self.config.screenshot {
                if let Err(e) = write_ppm(p, frame) {
                    crate::report!("cannot write {}: {e}", p.display());
                }
            }
            return None;
        }
        let mut inputs = inputs?;
        for &(from, player, b) in &self.config.hold {
            if self.frame >= from {
                inputs[player].press(b);
            }
        }
        Some(inputs)
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Some(Err(e)) = self.wav.take().map(Wav::finish) {
            eprintln!("cannot record the sound: {e}");
        }
    }
}

fn write_ppm(path: &Path, f: Frame) -> std::io::Result<()> {
    let mut out = format!("P6\n{} {}\n255\n", f.width, f.height).into_bytes();
    out.extend(f.pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]));
    crate::system::write_file(path, &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripted_input_and_frame_limit() {
        let args = ["--frames", "3", "--hold", "start@2", "--hold", "2:a"].map(String::from);
        let mut h = Host::with_backend(Config::parse(args).unwrap(), Box::new(Headless));
        let f = Frame { width: 1, height: 1, pixels: &[0] };
        let first = h.present(f).unwrap();
        assert!(!first[0].held(Button::Start));
        assert!(first[1].held(Button::A) && !first[0].held(Button::A));
        assert!(h.present(f).unwrap()[0].held(Button::Start));
        assert_eq!(h.present(f), None);
        let args = ["--point", "50,25", "--point", "0,100,left@2"].map(String::from);
        let mut h = Host::with_backend(Config::parse(args).unwrap(), Box::new(Headless));
        assert_eq!(h.pointer(), Some(Pointer { x: 0.5, y: 0.25, ..Pointer::default() }));
        h.frame = 2;
        assert_eq!(h.pointer(), Some(Pointer { x: 0.0, y: 1.0, left: true, right: false }));
        assert!(Config::parse(["--point", "50"].map(String::from)).is_err());
        for bad in ["banana", "0:a", "5:a", "x:a"] {
            assert!(Config::parse(["--hold", bad].map(String::from)).is_err(), "{bad}");
        }
    }
}
