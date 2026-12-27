//! Starting a console, or several that are connected by a cable.
//!
//! Lifted code nests on the host stack, so each linked console has a thread.
//! But only one runs at a time, for a short while, and then hands over to the
//! next. What one sends reaches the others only after such a turn, so nobody
//! has to go back in time, and a run can be repeated exactly.

use crate::{Console, Machine};
use lift_runtime::abi::Program;
use lift_runtime::sound::Sample;
use lift_runtime::{Backend, Button, Config, Frame, Host, Input, Inputs};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// Clocks per turn. Whatever is sent must take longer to arrive.
const TURN: u64 = 2048;

struct State {
    turn: usize,
    /// Consoles that still take turns.
    alive: Vec<bool>,
    /// The first console was turned off.
    quit: bool,
    /// What is on its way to each console, with the time of arrival.
    messages: Vec<VecDeque<(u64, u16)>>,
    pictures: Vec<Vec<u32>>,
    inputs: Inputs,
    /// Instructions each console has interpreted.
    interpreted: Vec<u64>,
}

struct Shared {
    state: Mutex<State>,
    /// One for each console, so that only the next one wakes up.
    wake: Vec<Condvar>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn pass_on(&self, s: &mut State, me: usize) {
        let n = s.alive.len();
        if let Some(next) = (1..=n).map(|k| (me + k) % n).find(|k| s.alive[*k]) {
            s.turn = next;
            self.wake[next].notify_one();
        }
    }

    fn wait<'a>(&self, mut s: MutexGuard<'a, State>, me: usize) -> MutexGuard<'a, State> {
        while s.turn != me && !s.quit {
            s = self.wake[me].wait(s).unwrap_or_else(|e| e.into_inner());
        }
        s
    }
}

/// One end of the cable.
pub struct Cable {
    shared: Arc<Shared>,
    me: usize,
    next: u64,
    /// Cached from the shared state.
    received: VecDeque<(u64, u16)>,
}

impl Cable {
    /// When [`Cable::sync`] must be called at the latest.
    pub fn next_event(&self) -> u64 {
        self.received.front().map_or(self.next, |m| m.0.min(self.next))
    }

    /// Let the others catch up.
    pub fn sync(&mut self, now: u64) {
        while self.next <= now {
            let mut s = self.shared.lock();
            if s.quit {
                self.next = u64::MAX;
                return;
            }
            self.shared.pass_on(&mut s, self.me);
            let mut s = self.shared.wait(s, self.me);
            self.received.append(&mut s.messages[self.me]);
            self.received.make_contiguous().sort();
            self.next += TURN;
        }
    }

    /// Send to all others.
    pub fn send(&mut self, arrival: u64, v: u16) {
        let mut s = self.shared.lock();
        for (n, queue) in s.messages.iter_mut().enumerate() {
            if n != self.me {
                queue.push_back((arrival, v));
            }
        }
    }

    /// What has arrived, and when.
    pub fn receive(&mut self, now: u64) -> Option<(u64, u16)> {
        self.received.front().filter(|m| m.0 <= now)?;
        self.received.pop_front()
    }
}

impl Drop for Cable {
    fn drop(&mut self) {
        let mut s = self.shared.lock();
        s.alive[self.me] = false;
        if s.turn == self.me {
            self.shared.pass_on(&mut s, self.me);
        }
    }
}

/// The screens of all consoles in one picture.
struct Together {
    shared: Arc<Shared>,
    host: Host,
    canvas: Vec<u32>,
}

/// Consoles next to each other, and above.
fn grid(consoles: usize) -> (usize, usize) {
    (consoles.min(2), consoles.div_ceil(2))
}

impl Backend for Together {
    fn present(&mut self, frame: Frame) -> Option<Inputs> {
        let mut s = self.shared.lock();
        let (columns, rows) = grid(s.pictures.len());
        let (width, height) = (frame.width * columns, frame.height * rows);
        self.canvas.resize(width * height, 0);
        s.pictures[0].clear();
        s.pictures[0].extend_from_slice(frame.pixels);
        for (n, picture) in s.pictures.iter().enumerate() {
            let at = n / columns * frame.height * width + n % columns * frame.width;
            for (y, line) in picture.chunks_exact(frame.width).enumerate() {
                self.canvas[at + y * width..][..frame.width].copy_from_slice(line);
            }
        }
        drop(s);
        let inputs = self.host.present(Frame { width, height, pixels: &self.canvas })?;
        self.shared.lock().inputs = inputs;
        Some(inputs)
    }
    fn play(&mut self, samples: &[Sample]) {
        self.host.play(samples);
    }
    fn interpreted(&mut self, total: u64) {
        let mut s = self.shared.lock();
        s.interpreted[0] = total;
        let all = s.interpreted.iter().sum();
        drop(s);
        self.host.interpreted(all);
    }
}

/// The host of the other consoles.
struct Distant {
    shared: Arc<Shared>,
    me: usize,
}

impl Backend for Distant {
    fn present(&mut self, frame: Frame) -> Option<Inputs> {
        let mut s = self.shared.lock();
        s.pictures[self.me].clear();
        s.pictures[self.me].extend_from_slice(frame.pixels);
        let mut inputs = [Input::default(); lift_runtime::MAX_PLAYERS];
        inputs[0] = s.inputs[self.me];
        (!s.quit).then_some(inputs)
    }
    fn interpreted(&mut self, total: u64) {
        self.shared.lock().interpreted[self.me] = total;
    }
}

/// Ends the others when the first console does, however that happens.
struct Quit(Arc<Shared>);

impl Drop for Quit {
    fn drop(&mut self) {
        self.0.lock().quit = true;
        self.0.wake.iter().for_each(|w| w.notify_all());
    }
}

/// Run a program until the host stops it.
pub fn play(program: Program, console: &'static Console, mut config: Config) -> Result<(), String> {
    config.fps = console.fps;
    if config.link < 2 {
        let host = Host::open(config, console.controller, console.width, console.height)?;
        Machine::new(program, console, host)?.run();
        return Ok(());
    }

    let count = config.link;
    let mut controller = console.controller;
    // One console is one player.
    let each: Vec<&'static [Button]> = vec![console.controller.players[0]; count];
    controller.players = each.leak();
    let shared = Arc::new(Shared {
        state: Mutex::new(State {
            turn: 0,
            alive: vec![true; count],
            quit: false,
            messages: vec![VecDeque::new(); count],
            pictures: vec![vec![]; count],
            inputs: Inputs::default(),
            interpreted: vec![0; count],
        }),
        wake: (0..count).map(|_| Condvar::new()).collect(),
    });
    let machine = {
        let shared = shared.clone();
        let (with, save, disc) = (config.with.clone(), config.save.clone(), config.disc.clone());
        let verbose = config.verbose;
        move |me: usize, backend: Box<dyn Backend>| {
            let save =
                save.as_ref().map(|p| if me == 0 { p.clone() } else { p.with_extension(format!("{}.sav", me + 1)) });
            // The real host deals with everything else.
            let config = Config { save, verbose, with: with.clone(), disc: disc.clone(), ..Config::default() };
            let mut m = Machine::new(program.clone(), console, Host::with_backend(config, backend))?;
            let cable = Cable { shared: shared.clone(), me, next: 0, received: VecDeque::new() };
            let plugged = m.bus.plug_in(cable);
            m.reschedule();
            plugged.map_err(|_| format!("the {} has no socket for a cable", console.controller.name))?;
            Ok::<_, String>(m)
        }
    };
    let (columns, rows) = grid(count);
    let host = Host::open(config, controller, console.width * columns, console.height * rows)?;
    let mut first = machine(0, Box::new(Together { shared: shared.clone(), host, canvas: vec![] }))?;
    std::thread::scope(|scope| {
        let quit = Quit(shared.clone());
        for me in 1..count {
            let (machine, shared) = (machine.clone(), shared.clone());
            let run = move || {
                // Not even its creation may overlap with the others.
                drop(shared.wait(shared.lock(), me));
                match machine(me, Box::new(Distant { shared: shared.clone(), me })) {
                    Ok(mut m) => m.run(),
                    Err(e) => lift_runtime::report!("console {}: {e}", me + 1),
                }
            };
            let thread = std::thread::Builder::new().stack_size(256 << 20);
            thread.spawn_scoped(scope, run).map_err(|e| e.to_string())?;
        }
        first.run();
        drop(quit);
        Ok(())
    })
}
