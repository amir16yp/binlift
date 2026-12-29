//! The mouse that came with Mario Paint, in a controller port.
//!
//! It only tells how far it moved, so the program's pointer need not be where
//! the host's is. To bring the two together, the mouse goes on moving while the
//! host's pointer is at an edge of the picture, until the program's is there.
//!
//! Where it is known in which variables a program keeps its pointer, the mouse
//! moves by what is missing between the two, so that they stay together. That is
//! only while the program's pointer follows: parts of a program may have another.

use crate::ppu::{HEIGHT, WIDTH};
use lift_runtime::Pointer;

/// Dots per picture that it moves while the host's pointer is at an edge.
const PUSH: f32 = 8.0;
/// The furthest that it still has to tell when the program does not ask.
const FURTHEST: f32 = 256.0;
/// Pressed when the program's pointer is more dots away than this, as by a tap
/// on a touch screen, a button waits for it, but not for more pictures than this.
const FAR: f32 = 8.0;
const PATIENCE: u8 = 6;

#[derive(Default)]
pub struct Mouse {
    /// Where the host's pointer was last, and how many dots it has moved since
    /// the program last asked.
    last: Option<(f32, f32)>,
    moved: (f32, f32),
    /// Where the program's pointer was last, and whether it did not move as told.
    program: Option<(f32, f32)>,
    ignores: bool,
    /// How far it was told to move one picture ago, which does not show yet,
    /// and since. It takes the program a picture to do as it is told.
    told: [(f32, f32); 2],
    /// A press that waits until the program's pointer is there, and for how long.
    waits: Option<(Pointer, u8)>,
    left: bool,
    right: bool,
    /// How far it says it moved: the distance, half as much again, or double.
    speed: u8,
}

impl Mouse {
    /// Take over where the host's pointer is. `program` is where the program's
    /// is, in dots, if that is known.
    pub fn point(&mut self, p: Pointer, program: Option<(f32, f32)>) {
        let p = self.arrive(p, program);
        let size = (WIDTH as f32, HEIGHT as f32);
        let at = (p.x * size.0, p.y * size.1);
        let push = |at: f32, size: f32| match at {
            _ if at < 1.0 => -PUSH,
            _ if at >= size - 1.0 => PUSH,
            _ => 0.0,
        };
        if let Some((x, y)) = self.last {
            let (x, y) = (at.0 - x + push(at.0, size.0), at.1 - y + push(at.1, size.1));
            self.moved.0 = (self.moved.0 + x).clamp(-FURTHEST, FURTHEST);
            self.moved.1 = (self.moved.1 + y).clamp(-FURTHEST, FURTHEST);
        }
        self.last = Some(at);
        if let Some(now) = program {
            let [told, coming] = self.told;
            self.told = [coming, (0.0, 0.0)];
            if let Some(before) = self.program.filter(|_| told != (0.0, 0.0)) {
                self.ignores = (now.0 - before.0) * told.0 + (now.1 - before.1) * told.1 <= 0.0;
            }
            if !self.ignores {
                self.moved = ((at.0 - now.0 - coming.0).trunc(), (at.1 - now.1 - coming.1).trunc());
            }
        }
        self.program = program;
        (self.left, self.right) = (p.left, p.right);
    }

    /// Point at where a button was pressed until the program's pointer is there,
    /// and press it then.
    fn arrive(&mut self, p: Pointer, program: Option<(f32, f32)>) -> Pointer {
        let Some(now) = program.filter(|_| !self.ignores) else {
            return self.waits.take().map_or(p, |w| w.0);
        };
        let away = |p: Pointer| (p.x * WIDTH as f32 - now.0).abs().max((p.y * HEIGHT as f32 - now.1).abs());
        let (press, left) = match self.waits.take() {
            Some((press, left)) if left == 0 || away(press) < 2.0 => return press,
            Some((press, left)) => (press, left - 1),
            None if (p.left && !self.left || p.right && !self.right) && away(p) > FAR => (p, PATIENCE),
            None => return p,
        };
        self.waits = Some((press, left));
        Pointer { left: self.left, right: self.right, ..press }
    }

    /// The 32 bits that it sends, the first on top, and start to count anew.
    pub fn latch(&mut self) -> u32 {
        let factor = [1.0, 1.5, 2.0][self.speed as usize];
        // A sign and seven bits. What does not fit is sent the next time.
        let count = |moved: &mut f32| {
            let n = (*moved * factor).trunc().clamp(-127.0, 127.0);
            *moved -= n / factor;
            ((n < 0.0) as u32) << 7 | n.abs() as u32
        };
        let before = self.moved;
        let (x, y) = (count(&mut self.moved.0), count(&mut self.moved.1));
        self.told[1].0 += before.0 - self.moved.0;
        self.told[1].1 += before.1 - self.moved.1;
        let buttons = (self.right as u32) << 7 | (self.left as u32) << 6;
        (buttons | (self.speed as u32) << 4 | 1) << 16 | y << 8 | x
    }

    /// A program changes the speed by reading while it holds the latch.
    pub fn next_speed(&mut self) {
        self.speed = (self.speed + 1) % 3;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_what_it_moved() {
        let mut m = Mouse::default();
        let at = |x: f32, y: f32, left| Pointer { x: x / 256.0, y: y / 224.0, left, right: false };
        m.point(at(100.0, 100.0, false), None);
        assert_eq!(m.latch(), 0x0001_0000, "where it starts is no movement");
        m.point(at(103.0, 98.0, true), None);
        assert_eq!(m.latch(), 0x0041_8203);
        assert_eq!(m.latch(), 0x0041_0000);
        m.point(at(253.0, 98.0, false), None);
        assert_eq!([m.latch(), m.latch()], [0x0001_007f, 0x0001_0017], "the rest comes later");
        m.next_speed();
        m.next_speed();
        m.point(at(248.0, 98.0, false), None);
        assert_eq!(m.latch(), 0x0021_008a);
    }

    #[test]
    fn goes_on_at_an_edge() {
        let mut m = Mouse::default();
        for _ in 0..3 {
            m.point(Pointer { x: 0.0, y: 0.5, left: false, right: false }, None);
        }
        assert_eq!(m.latch(), 0x0001_0090);
        for _ in 0..100 {
            m.point(Pointer { x: 1.0, y: 0.5, left: false, right: false }, None);
        }
        assert_eq!([m.latch(), m.latch(), m.latch(), m.latch()], [0x0001_007f, 0x0001_007f, 0x0001_0002, 0x0001_0000]);
    }

    /// A program that starts elsewhere, and keeps its pointer off the edges.
    #[test]
    fn brings_the_two_pointers_together() {
        let mut m = Mouse::default();
        let mut hand = (128.0, 100.0);
        let mut coming = 0;
        let mut show = |x: f32, y: f32, moves: bool, times: u32| {
            for _ in 0..times {
                m.point(Pointer { x: x / 256.0, y: y / 224.0, left: false, right: false }, Some(hand));
                let bits = std::mem::replace(&mut coming, m.latch());
                let step = |n: u32| (n & 0x7f) as f32 * if n & 0x80 != 0 { -1.0 } else { 1.0 };
                if moves {
                    hand = ((hand.0 + step(bits)).clamp(24.0, 232.0), (hand.1 + step(bits >> 8)).clamp(32.0, 184.0));
                }
            }
            hand
        };
        show(60.0, 60.0, true, 1);
        assert_eq!(show(62.0, 60.0, true, 5), (62.0, 60.0));
        assert_eq!(show(0.0, 0.0, true, 9), (24.0, 32.0));
        assert_eq!(show(200.0, 150.0, true, 7), (200.0, 150.0));
        // Steadily moved, it stays that one picture behind.
        for x in 1..20 {
            show(200.0 - 5.0 * x as f32, 150.0, true, 1);
        }
        assert_eq!(show(105.0, 150.0, true, 2), (105.0, 150.0));
        // Another pointer is moved now: it is told of movement, and no more.
        show(107.0, 150.0, false, 3);
        assert_eq!(show(107.0, 150.0, true, 3), (105.0, 150.0));
    }

    /// Taps on a touch screen: there and pressed at once, and released again.
    #[test]
    fn a_button_waits_for_the_pointer() {
        let mut m = Mouse::default();
        let (mut hand, mut coming, mut pressed) = ((128.0, 100.0), 0, vec![]);
        let mut show = |x: f32, y: f32, left: bool, times: u32| {
            for _ in 0..times {
                m.point(Pointer { x: x / 256.0, y: y / 224.0, left, right: false }, Some(hand));
                let bits = std::mem::replace(&mut coming, m.latch());
                let step = |n: u32| (n & 0x7f) as f32 * if n & 0x80 != 0 { -1.0 } else { 1.0 };
                hand = (hand.0 + step(bits), hand.1 + step(bits >> 8));
                if coming >> 16 & 0x40 != 0 {
                    pressed.push(hand);
                }
            }
            std::mem::take(&mut pressed)
        };
        // The first that is seen of the host's pointer may be a tap.
        for at in [(70.0, 60.0), (200.0, 150.0)] {
            assert_eq!(show(at.0, at.1, true, 1), []);
            assert_eq!(show(at.0, at.1, false, 9), [at]);
        }
        // Where the pointer is already, there is nothing to wait for.
        assert_eq!(show(200.0, 150.0, true, 1), [(200.0, 150.0)]);
    }
}
