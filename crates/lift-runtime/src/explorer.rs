//! A player for trial runs, which the lifter watches to find code.

use crate::{Backend, Button, Frame, Input, Inputs};

/// How long an [`Explorer`] only watches, to see the demonstrations that games
/// show when nobody plays.
const WATCH: usize = 1800;

/// Plays, to reach as much of a game as it can: watches for a while, then starts
/// it, moves about and presses the other buttons. Start is pressed twice now and then, which gets
/// past a title or "game over" screen and does no more than pause and go on in
/// a game.
#[derive(Default)]
pub struct Explorer {
    frame: usize,
}

impl Backend for Explorer {
    fn present(&mut self, _: Frame) -> Option<Inputs> {
        use Button::*;
        self.frame += 1;
        let mut input = Input::default();
        let Some(n) = self.frame.checked_sub(WATCH) else { return Some(Inputs::default()) };
        if (n < 900 && n % 60 < 6) || n % 900 < 6 || (30..36).contains(&(n % 900)) {
            input.press(Start);
        } else if n >= 120 {
            // Mostly to the right, now and then every other way.
            input.press([Right, Right, Right, Left, Right, Down, Right, Up][n / 240 % 8]);
            if n % 50 < 24 {
                input.press(A);
            }
            if n / 120 % 3 != 0 && n % 16 < 8 {
                input.press(B);
            }
            if n % 130 < 6 {
                input.press(Y);
            }
            if n % 410 < 6 {
                input.press(X);
            }
        }
        let mut inputs = Inputs::default();
        inputs[0] = input;
        Some(inputs)
    }
}

/// Where a trial run went other than from one instruction to the next: the
/// places that lifted code should be able to start at.
#[derive(Default)]
pub struct Arrivals {
    pub at: std::collections::BTreeSet<u64>,
    next: Option<u64>,
    anywhere: bool,
    interrupted: Option<u64>,
}

impl Arrivals {
    /// Before the instruction at `at` runs. `next` is the address that follows
    /// it, unless it is a transfer. `returns` marks a return from an interrupt,
    /// which may lead anywhere and so says nothing.
    pub fn visit(&mut self, at: u64, next: Option<u64>, returns: bool) {
        let resumed = self.interrupted == Some(at);
        if resumed {
            self.interrupted = None;
        }
        if !resumed && !self.anywhere && self.next != Some(at) {
            self.at.insert(at);
        }
        (self.next, self.anywhere) = (next, returns);
    }

    /// An interrupt is taken: coming back to `at` says nothing.
    pub fn interrupt(&mut self, at: u64) {
        self.interrupted = Some(at);
    }
}
