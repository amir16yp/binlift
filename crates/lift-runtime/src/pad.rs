//! What can be pressed on a gamepad, whatever its make.

/// The four action buttons go by position, because makers disagree on their
/// letters: `South` is A on an Xbox pad, B on a Nintendo one, and a cross on a
/// PlayStation one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadInput {
    Up,
    Down,
    Left,
    Right,
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    Start,
    Select,
    LeftStick,
    RightStick,
    LeftStickUp,
    LeftStickDown,
    LeftStickLeft,
    LeftStickRight,
    RightStickUp,
    RightStickDown,
    RightStickLeft,
    RightStickRight,
}

impl PadInput {
    #[rustfmt::skip]
    pub const ALL: [PadInput; 24] = {
        use PadInput::*;
        [
            Up, Down, Left, Right, South, East, West, North,
            LeftShoulder, RightShoulder, LeftTrigger, RightTrigger, Start, Select, LeftStick, RightStick,
            LeftStickUp, LeftStickDown, LeftStickLeft, LeftStickRight,
            RightStickUp, RightStickDown, RightStickLeft, RightStickRight,
        ]
    };

    pub fn name(self) -> String {
        format!("{self:?}")
    }

    pub fn parse(s: &str) -> Option<PadInput> {
        Self::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(s))
    }
}
