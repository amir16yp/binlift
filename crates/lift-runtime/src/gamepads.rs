//! Gamepads connected to the system, by way of gilrs.

use crate::pad::PadInput;
use gilrs::{Axis, Button, Gamepad, GamepadId, Gilrs};
use std::mem::ManuallyDrop;

/// How far a stick must be pushed to count as pressed in a direction.
const THRESHOLD: f32 = 0.5;

pub struct Gamepads {
    /// `None` if the system does not support gamepads. Never dropped, because
    /// Windows then unloads its gamepad library while a thread of that is still
    /// running, which crashes the program on its way out.
    gilrs: Option<ManuallyDrop<Gilrs>>,
    /// Pads in the order they were connected. The place of one that was
    /// unplugged stays empty until another takes it, so that nobody else's
    /// player changes.
    slots: Vec<Option<GamepadId>>,
}

impl Gamepads {
    pub fn open() -> Gamepads {
        let gilrs = Gilrs::new().map(ManuallyDrop::new).map_err(|e| eprintln!("cannot use gamepads: {e}")).ok();
        let mut pads = Gamepads { gilrs, slots: vec![] };
        pads.update();
        pads
    }

    /// Read what has happened since the last call.
    pub fn update(&mut self) {
        let Some(gilrs) = &mut self.gilrs else { return };
        while gilrs.next_event().is_some() {}
        let connected: Vec<GamepadId> = gilrs.gamepads().map(|(id, _)| id).collect();
        assign(&mut self.slots, &connected);
    }

    /// Everything pressed, with the number of the pad.
    pub fn pressed(&self) -> Vec<(usize, PadInput)> {
        let Some(gilrs) = &self.gilrs else { return vec![] };
        let pads = self.slots.iter().enumerate().filter_map(|(n, id)| Some((n, gilrs.connected_gamepad((*id)?)?)));
        pads.flat_map(|(n, pad)| PadInput::ALL.into_iter().filter(move |&i| is_pressed(&pad, i)).map(move |i| (n, i)))
            .collect()
    }
}

/// Free the places of pads that are gone, and give new ones the first free.
fn assign<T: Copy + PartialEq>(slots: &mut Vec<Option<T>>, connected: &[T]) {
    for slot in slots.iter_mut() {
        *slot = slot.filter(|id| connected.contains(id));
    }
    for &id in connected {
        if !slots.contains(&Some(id)) {
            match slots.iter_mut().find(|s| s.is_none()) {
                Some(free) => *free = Some(id),
                None => slots.push(Some(id)),
            }
        }
    }
}

fn is_pressed(pad: &Gamepad, input: PadInput) -> bool {
    use PadInput as P;
    // Axes point right and up.
    let pushed = |axis, sign: f32| pad.value(axis) * sign > THRESHOLD;
    let button = match input {
        P::Up => Button::DPadUp,
        P::Down => Button::DPadDown,
        P::Left => Button::DPadLeft,
        P::Right => Button::DPadRight,
        P::South => Button::South,
        P::East => Button::East,
        P::West => Button::West,
        P::North => Button::North,
        // What gilrs calls the first trigger is the shoulder button.
        P::LeftShoulder => Button::LeftTrigger,
        P::RightShoulder => Button::RightTrigger,
        P::LeftTrigger => Button::LeftTrigger2,
        P::RightTrigger => Button::RightTrigger2,
        P::Start => Button::Start,
        P::Select => Button::Select,
        P::LeftStick => Button::LeftThumb,
        P::RightStick => Button::RightThumb,
        P::LeftStickUp => return pushed(Axis::LeftStickY, 1.0),
        P::LeftStickDown => return pushed(Axis::LeftStickY, -1.0),
        P::LeftStickLeft => return pushed(Axis::LeftStickX, -1.0),
        P::LeftStickRight => return pushed(Axis::LeftStickX, 1.0),
        P::RightStickUp => return pushed(Axis::RightStickY, 1.0),
        P::RightStickDown => return pushed(Axis::RightStickY, -1.0),
        P::RightStickLeft => return pushed(Axis::RightStickX, -1.0),
        P::RightStickRight => return pushed(Axis::RightStickX, 1.0),
    };
    pad.is_pressed(button)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_keep_their_players() {
        let mut slots = vec![];
        assign(&mut slots, &['a', 'b']);
        assert_eq!(slots, [Some('a'), Some('b')]);
        assign(&mut slots, &['b']);
        assert_eq!(slots, [None, Some('b')], "b is still the second");
        assign(&mut slots, &['b', 'c', 'd']);
        assert_eq!(slots, [Some('c'), Some('b'), Some('d')]);
    }

    /// Works whether or not a pad is connected.
    #[test]
    fn opens() {
        let mut pads = Gamepads::open();
        pads.update();
        assert!(pads.pressed().iter().all(|p| p.0 < pads.slots.len()));
    }
}
