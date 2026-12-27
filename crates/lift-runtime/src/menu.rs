//! The settings menu, where keys and gamepad buttons are bound to actions, and
//! the performance display is turned on and off.
//!
//! It draws into a plain pixel buffer and is fed key names, gamepad buttons and
//! clicks, so it looks and works the same on every system and with every
//! backend. It shows the actions of one player at a time, on several pages if
//! they do not fit on one.

use crate::font;
use crate::host::Frame;
use crate::pad::PadInput;
use crate::settings::{Bindings, Controller};

pub const WIDTH: usize = 360;
pub const HEIGHT: usize = 240;

const ROWS_TOP: usize = 24;
const ROW: usize = 13;
/// How many rows of bindings a page holds.
const PER_PAGE: usize = (FOOTER_TOP - ROWS_TOP) / ROW;
/// Where the arrows that turn the page are, beside the title.
const PREVIOUS_X: usize = 292;
const NEXT_PAGE_X: usize = 340;
const NAME_X: usize = 16;
const KEYS_X: usize = 88;
const ADD_X: usize = 316;
const CLEAR_X: usize = 334;
const FOOTER_TOP: usize = 209;
const NEXT: &str = "Next player";
/// The entry that switches the performance display, labelled by its state.
const HUD: &str = "HUD: off";
const HUD_ON: &str = "HUD: on";
const FOOTER: [(&str, usize); 5] = [("Defaults", 16), (NEXT, 80), ("Save", 166), ("Cancel", 208), (HUD, 284)];
/// For platforms with a single player.
const SHORT_FOOTER: [(&str, usize); 4] = [FOOTER[0], FOOTER[2], FOOTER[3], FOOTER[4]];
const HINT_TOP: usize = 227;

const BACK: u32 = 0x1b1e27;
const PANEL: u32 = 0x2b303d;
const SELECTED: u32 = 0x3d5a9e;
const CAPTURE: u32 = 0xa8562a;
const TEXT: u32 = 0xe8eaf0;
const DIM: u32 = 0x9aa1b3;
const ERROR: u32 = 0xff8a80;

/// What the user wants after an event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Stay,
    Save,
    Cancel,
}

pub struct Menu<'a> {
    controller: &'a Controller,
    pub bindings: Bindings,
    /// Whether the performance display is to be shown.
    pub hud: bool,
    player: usize,
    /// A row of the player, or past those an entry of the footer.
    selected: usize,
    /// The page on screen, which stays while the footer is selected.
    page: usize,
    /// What is pressed next is bound to the selected row; `true` keeps what it
    /// has.
    capture: Option<bool>,
    /// Shown until the next event.
    pub error: Option<String>,
    pixels: Vec<u32>,
}

impl<'a> Menu<'a> {
    pub fn new(controller: &'a Controller, bindings: Bindings, hud: bool) -> Menu<'a> {
        let pixels = vec![0; WIDTH * HEIGHT];
        Menu { controller, bindings, hud, player: 0, selected: 0, page: 0, capture: None, error: None, pixels }
    }

    /// The rows of the player among all bindings.
    fn player_rows(&self) -> std::ops::Range<usize> {
        let first = self.bindings.0.partition_point(|b| b.player < self.player);
        first..self.bindings.0.partition_point(|b| b.player <= self.player)
    }

    fn rows(&self) -> usize {
        self.player_rows().len()
    }

    fn pages(&self) -> usize {
        self.rows().div_ceil(PER_PAGE).max(1)
    }

    /// The rows of the player that are on screen.
    fn visible(&self) -> std::ops::Range<usize> {
        let first = self.page * PER_PAGE;
        first..self.rows().min(first + PER_PAGE)
    }

    /// Selects a row or an entry of the footer, turning to the page of a row.
    fn select(&mut self, selected: usize) {
        self.selected = selected;
        if selected < self.rows() {
            self.page = selected / PER_PAGE;
        }
    }

    /// Goes some pages forward, around the end. A selected row keeps its place
    /// on the screen, as far as the new page reaches.
    fn turn(&mut self, forward: usize) {
        let pages = self.pages();
        self.page = (self.page + forward) % pages;
        if self.selected < self.rows() {
            self.selected = (self.page * PER_PAGE + self.selected % PER_PAGE).min(self.rows() - 1);
        }
    }

    fn row(&self) -> usize {
        self.player_rows().start + self.selected
    }

    fn footer(&self) -> &'static [(&'static str, usize)] {
        if self.controller.players.len() > 1 {
            &FOOTER
        } else {
            &SHORT_FOOTER
        }
    }

    fn clear(&mut self) {
        let row = self.row();
        self.bindings.0[row].keys.clear();
        self.bindings.0[row].pad.clear();
    }

    pub fn key(&mut self, key: &str) -> Outcome {
        self.error = None;
        let (rows, count) = (self.rows(), self.rows() + self.footer().len());
        if let Some(keep) = self.capture.take() {
            let row = self.row();
            if !keep {
                self.bindings.0[row].keys.clear();
            }
            self.bindings.bind_key(row, key);
            return Outcome::Stay;
        }
        match key {
            "Up" => self.select((self.selected + count - 1) % count),
            "Down" => self.select((self.selected + 1) % count),
            "Left" if self.selected < rows => self.turn(self.pages() - 1),
            "Right" if self.selected < rows => self.turn(1),
            "Left" if self.selected > rows => self.selected -= 1,
            "Right" if self.selected >= rows && self.selected + 1 < count => self.selected += 1,
            "Enter" | "NumPadEnter" if self.selected < rows => self.capture = Some(false),
            "Enter" | "NumPadEnter" => return self.press(self.selected - rows),
            "Insert" if self.selected < rows => self.capture = Some(true),
            "Delete" | "Backspace" if self.selected < rows => self.clear(),
            "Escape" => return Outcome::Cancel,
            _ => {}
        }
        Outcome::Stay
    }

    /// A button on any gamepad, so that one is enough to set up all players.
    pub fn pad(&mut self, input: PadInput) -> Outcome {
        if let Some(keep) = self.capture.take() {
            self.error = None;
            let row = self.row();
            if !keep {
                self.bindings.0[row].pad.clear();
            }
            self.bindings.bind_pad(row, input);
            return Outcome::Stay;
        }
        self.key(match input {
            PadInput::Up | PadInput::LeftStickUp => "Up",
            PadInput::Down | PadInput::LeftStickDown => "Down",
            PadInput::Left | PadInput::LeftStickLeft => "Left",
            PadInput::Right | PadInput::LeftStickRight => "Right",
            PadInput::South | PadInput::Start => "Enter",
            PadInput::East => "Escape",
            PadInput::North => "Insert",
            PadInput::West => "Delete",
            _ => return Outcome::Stay,
        })
    }

    pub fn click(&mut self, x: usize, y: usize) -> Outcome {
        self.error = None;
        // Clicking anywhere is the way out of waiting for a button.
        if self.capture.take().is_some() {
            return Outcome::Stay;
        }
        if self.pages() > 1 && y < ROWS_TOP {
            if (PREVIOUS_X - 4..PREVIOUS_X + 10).contains(&x) {
                self.turn(self.pages() - 1);
            } else if (NEXT_PAGE_X - 4..NEXT_PAGE_X + 10).contains(&x) {
                self.turn(1);
            }
        } else if (FOOTER_TOP..FOOTER_TOP + ROW).contains(&y) {
            let hit = self.footer().iter().position(|&(label, at)| footer_box(label, at).contains(&x));
            if let Some(i) = hit {
                self.selected = self.rows() + i;
                return self.press(i);
            }
        } else if (ROWS_TOP..ROWS_TOP + ROW * self.visible().len()).contains(&y) {
            self.selected = self.visible().start + (y - ROWS_TOP) / ROW;
            if x >= CLEAR_X {
                self.clear();
            } else {
                self.capture = Some(x >= ADD_X);
            }
        }
        Outcome::Stay
    }

    fn press(&mut self, footer: usize) -> Outcome {
        match self.footer()[footer].0 {
            "Defaults" => self.bindings = Bindings::defaults(self.controller),
            NEXT => {
                self.player = (self.player + 1) % self.controller.players.len();
                // Players may have different numbers of rows.
                self.page = 0;
                self.selected = self.rows() + footer;
            }
            HUD => self.hud = !self.hud,
            "Save" => return Outcome::Save,
            _ => return Outcome::Cancel,
        }
        Outcome::Stay
    }

    pub fn draw(&mut self) -> Frame<'_> {
        self.pixels.fill(BACK);
        let mut title = format!("{} controls", self.controller.name);
        if self.controller.players.len() > 1 {
            title += &format!(", player {}", self.player + 1);
        }
        self.text(NAME_X, 9, &title, TEXT);
        if self.pages() > 1 {
            let number = format!("{}/{}", self.page + 1, self.pages());
            self.text(PREVIOUS_X, 9, "<", TEXT);
            self.text(PREVIOUS_X + 16, 9, &number, DIM);
            self.text(NEXT_PAGE_X, 9, ">", TEXT);
        }
        let first = self.player_rows().start;
        for (line, row) in self.visible().enumerate() {
            let y = ROWS_TOP + line * ROW;
            let (selected, waiting) = (row == self.selected, row == self.selected && self.capture.is_some());
            let back = if waiting { CAPTURE } else { SELECTED };
            self.fill(8..WIDTH - 8, y..y + ROW - 1, if selected { back } else { PANEL });
            let binding = &self.bindings.0[first + row];
            let name = binding.action.name();
            let pad = binding.pad.iter().map(|p| format!("Pad {}", p.name()));
            let keys: Vec<String> = binding.keys.iter().cloned().chain(pad).collect();
            let keys = match &keys[..] {
                _ if waiting => "press a key or gamepad button".into(),
                [] => "-".into(),
                _ => keys.join(", "),
            };
            self.text(NAME_X, y + 3, &name, TEXT);
            self.text(KEYS_X, y + 3, &shorten(&keys, (ADD_X - KEYS_X) / font::ADVANCE - 1), TEXT);
            self.text(ADD_X + 4, y + 3, "+", DIM);
            self.text(CLEAR_X + 4, y + 3, "x", DIM);
        }
        for (i, (label, at)) in self.footer().iter().copied().enumerate() {
            let back = if self.selected == self.rows() + i { SELECTED } else { PANEL };
            self.fill(footer_box(label, at), FOOTER_TOP..FOOTER_TOP + ROW, back);
            let label = if label == HUD && self.hud { HUD_ON } else { label };
            self.text(at + 6, FOOTER_TOP + 3, label, TEXT);
        }
        let (hint, color) = match &self.error {
            Some(e) => (e.clone(), ERROR),
            None if self.capture.is_some() => ("Press the key or button to bind, or click to stop".into(), DIM),
            None => ("Enter: change  Insert: add  Delete: clear  Esc: cancel".into(), DIM),
        };
        self.text(NAME_X, HINT_TOP, &shorten(&hint, (WIDTH - NAME_X) / font::ADVANCE), color);
        Frame { width: WIDTH, height: HEIGHT, pixels: &self.pixels }
    }

    fn fill(&mut self, x: std::ops::Range<usize>, y: std::ops::Range<usize>, color: u32) {
        for y in y {
            self.pixels[y * WIDTH + x.start..y * WIDTH + x.end].fill(color);
        }
    }

    fn text(&mut self, x: usize, y: usize, text: &str, color: u32) {
        for (dx, dy) in font::pixels(text) {
            self.pixels[(y + dy) * WIDTH + x + dx] = color;
        }
    }
}

fn footer_box(label: &str, at: usize) -> std::ops::Range<usize> {
    at..at + label.len() * font::ADVANCE + 12
}

fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.into();
    }
    text.chars().take(max - 3).chain("...".chars()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::PAD;
    use crate::{Action, Button, MAX_PLAYERS};

    fn menu() -> Menu<'static> {
        Menu::new(&PAD, Bindings::defaults(&PAD), false)
    }
    fn row_y(row: usize) -> usize {
        ROWS_TOP + row * ROW + 5
    }

    #[test]
    fn keyboard() {
        let mut m = menu();
        m.key("Down");
        m.key("Enter");
        // While waiting, keys that otherwise drive the menu can be bound.
        assert_eq!(m.key("Escape"), Outcome::Stay);
        assert_eq!(m.bindings.0[1].keys, ["Escape"]);
        assert_eq!(m.bindings.0[1].pad, [PadInput::South], "only the key was replaced");
        assert!(m.bindings.0[4].keys.is_empty(), "no longer quits");
        m.key("Insert");
        m.key("Q");
        assert_eq!(m.bindings.0[1].keys, ["Escape", "Q"]);
        m.key("Delete");
        assert!(m.bindings.0[1].keys.is_empty() && m.bindings.0[1].pad.is_empty());
        for _ in 0..4 {
            m.key("Down");
        }
        m.key("Enter");
        assert_eq!(m.bindings, Bindings::defaults(&PAD));
        m.key("Right");
        m.key("Right");
        assert_eq!(m.key("Enter"), Outcome::Save);
        assert_eq!(m.key("Escape"), Outcome::Cancel);
    }

    #[test]
    fn gamepad() {
        let mut m = menu();
        m.pad(PadInput::Down);
        m.pad(PadInput::South);
        // While waiting, buttons that otherwise drive the menu can be bound.
        assert_eq!(m.pad(PadInput::East), Outcome::Stay);
        assert_eq!(m.bindings.0[1].pad, [PadInput::East]);
        assert_eq!(m.bindings.0[1].keys, ["Z"], "only the gamepad's were replaced");
        assert!(m.bindings.0[0].pad.is_empty(), "taken away");
        assert_eq!(m.pad(PadInput::East), Outcome::Cancel);
    }

    #[test]
    fn players() {
        let mut m = menu();
        m.click(FOOTER[1].1 + 2, FOOTER_TOP + 2);
        assert_eq!((m.player, m.rows()), (1, 1));
        m.key("Up");
        assert_eq!(m.selected, 1, "still on the way through the footer");
        m.key("Up");
        m.key("Enter");
        m.key("K");
        assert_eq!(m.bindings.0[5].keys, ["K"]);
        assert_eq!(m.bindings.0[0].keys, ["X"]);
        m.draw();
        m.key("Down");
        m.key("Right");
        m.key("Enter");
        assert_eq!((m.player, m.selected), (0, 6), "back at the first, on the same button");

        let single = Controller { players: &[&[Button::A]], ..PAD };
        let mut m = Menu::new(&single, Bindings::defaults(&single), false);
        assert_eq!(m.click(FOOTER[1].1 + 2, FOOTER_TOP + 2), Outcome::Stay);
        assert_eq!(m.click(FOOTER[2].1 + 2, FOOTER_TOP + 2), Outcome::Save);
    }

    #[test]
    fn mouse() {
        let mut m = menu();
        m.click(KEYS_X, row_y(0));
        m.key("Q");
        assert_eq!(m.bindings.0[0].keys, ["Q"]);
        m.click(ADD_X + 2, row_y(0));
        m.key("W");
        assert_eq!(m.bindings.0[0].keys, ["Q", "W"]);
        m.click(ADD_X + 2, row_y(0));
        m.click(CLEAR_X + 2, row_y(0));
        assert_eq!(m.bindings.0[0].keys, ["Q", "W"], "the click only ended the wait");
        m.click(CLEAR_X + 2, row_y(0));
        assert!(m.bindings.0[0].keys.is_empty());
        assert_eq!(m.click(FOOTER[2].1 + 2, FOOTER_TOP + 2), Outcome::Save);
        assert_eq!(m.click(FOOTER[3].1 + 2, FOOTER_TOP + 2), Outcome::Cancel);
        assert_eq!(m.click(WIDTH - 1, HEIGHT - 1), Outcome::Stay);
    }

    #[test]
    fn performance_display() {
        let mut m = menu();
        assert_eq!(m.click(FOOTER[4].1 + 2, FOOTER_TOP + 2), Outcome::Stay);
        assert!(m.hud);
        // Defaults are about bindings only.
        m.click(FOOTER[0].1 + 2, FOOTER_TOP + 2);
        assert!(m.hud);
        // The last entry of the footer, also without a mouse.
        for _ in 0..FOOTER.len() {
            m.key("Right");
        }
        m.pad(PadInput::South);
        assert!(!m.hud);
        let boxes: Vec<_> = FOOTER.iter().map(|&(label, at)| footer_box(label, at)).collect();
        assert!(boxes.windows(2).all(|b| b[0].end <= b[1].start) && boxes[4].end <= WIDTH);
    }

    #[test]
    fn the_largest_controller_fits() {
        const EACH: &[Button] = &Button::ALL;
        let all = Controller { players: &[EACH; MAX_PLAYERS], ..PAD };
        let mut m = Menu::new(&all, Bindings::defaults(&all), true);
        assert_eq!(m.bindings.0[m.rows() - 1].action, Action::Quit);
        m.bindings.0[0].keys = vec!["RightBracket".into(); 20];
        m.error = Some("long ".repeat(50));
        for page in 0..m.pages() {
            assert_eq!(m.page, page);
            assert!(ROWS_TOP + ROW * m.visible().len() <= FOOTER_TOP);
            assert_eq!(m.draw().pixels.len(), WIDTH * HEIGHT);
            m.key("Right");
        }
        assert_eq!(m.page, 0, "around the end");
    }

    #[test]
    fn pages() {
        const EACH: &[Button] = &Button::ALL;
        let all = Controller { players: &[EACH; 2], ..PAD };
        let mut m = Menu::new(&all, Bindings::defaults(&all), false);
        let rows = m.rows();
        assert_eq!(m.pages(), 2);

        // Moving down the list goes on to the next page.
        for _ in 0..PER_PAGE {
            m.key("Down");
        }
        assert_eq!((m.page, m.selected), (1, PER_PAGE));
        // Turning the page keeps the place, as far as there are rows.
        m.key("Left");
        assert_eq!((m.page, m.selected), (0, 0));
        m.pad(PadInput::Down);
        m.pad(PadInput::Right);
        assert_eq!((m.page, m.selected), (1, PER_PAGE + 1));

        // A click on the second page changes the row that is shown there.
        m.click(KEYS_X, row_y(0));
        m.key("Q");
        assert_eq!(m.bindings.0[PER_PAGE].keys, ["Q"]);
        m.click(NEXT_PAGE_X + 2, 9);
        assert_eq!(m.page, 0);
        m.click(PREVIOUS_X + 2, 9);
        assert_eq!(m.page, 1);

        // The footer is below either page, and another player starts on the first.
        m.key("Up");
        m.key("Up");
        m.key("Up");
        assert_eq!((m.page, m.selected >= rows), (0, false));
        m.click(NEXT_PAGE_X + 2, 9);
        m.click(FOOTER[1].1 + 2, FOOTER_TOP + 2);
        assert_eq!((m.player, m.page), (1, 0));
    }
}
