//! Key and gamepad bindings and the `settings.json` they are kept in.
//!
//! ```json
//! { "platforms": { "nes": {
//!     "keys": { "A": ["X"], "Select": ["Backspace", "RightShift"] },
//!     "pad": { "A": ["East"] },
//!     "player2": { "keys": { "A": ["K"] }, "pad": { "A": ["South"] } }
//! } } }
//! ```
//!
//! Every guest platform has its own section, so programs for different ones
//! can share a file. Actions that are not listed keep their defaults, and an
//! empty list leaves an action without any.

use crate::host::Button;
use crate::pad::PadInput;
use serde_json::{json, Map, Value};
use std::io::ErrorKind;
use std::path::Path;

/// The controllers of a guest platform.
#[derive(Clone, Copy, Debug)]
pub struct Controller {
    /// Names the platform's section in the settings file.
    pub id: &'static str,
    /// Shown to the user.
    pub name: &'static str,
    /// The buttons each player has, in the order they are listed to the user.
    /// At most [`MAX_PLAYERS`](crate::MAX_PLAYERS).
    pub players: &'static [&'static [Button]],
}

/// Something a key or gamepad button can be bound to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Button(Button),
    /// Open the settings menu.
    Settings,
    Quit,
}

impl Action {
    pub fn name(self) -> String {
        match self {
            Action::Button(b) => format!("{b:?}"),
            other => format!("{other:?}"),
        }
    }

    fn default_keys(self) -> &'static [&'static str] {
        match self {
            Action::Button(Button::Up) => &["Up"],
            Action::Button(Button::Down) => &["Down"],
            Action::Button(Button::Left) => &["Left"],
            Action::Button(Button::Right) => &["Right"],
            Action::Button(Button::A) => &["X"],
            Action::Button(Button::B) => &["Z"],
            Action::Button(Button::X) => &["S"],
            Action::Button(Button::Y) => &["C"],
            Action::Button(Button::L) => &["A"],
            Action::Button(Button::R) => &["D"],
            Action::Button(Button::Start) => &["Enter"],
            Action::Button(Button::Select) => &["Backspace", "RightShift"],
            Action::Button(Button::L2) => &["Q"],
            Action::Button(Button::R2) => &["E"],
            Action::Settings => &["F1"],
            Action::Quit => &["Escape"],
        }
    }

    /// Buttons are where they are on a Super Nintendo controller.
    fn default_pad(self) -> &'static [PadInput] {
        use PadInput as P;
        match self {
            Action::Button(Button::Up) => &[P::Up, P::LeftStickUp],
            Action::Button(Button::Down) => &[P::Down, P::LeftStickDown],
            Action::Button(Button::Left) => &[P::Left, P::LeftStickLeft],
            Action::Button(Button::Right) => &[P::Right, P::LeftStickRight],
            Action::Button(Button::A) => &[P::East],
            Action::Button(Button::B) => &[P::South],
            Action::Button(Button::X) => &[P::North],
            Action::Button(Button::Y) => &[P::West],
            Action::Button(Button::L) => &[P::LeftShoulder, P::LeftTrigger],
            Action::Button(Button::R) => &[P::RightShoulder, P::RightTrigger],
            Action::Button(Button::Start) => &[P::Start],
            Action::Button(Button::Select) => &[P::Select],
            Action::Button(Button::L2) => &[P::LeftTrigger],
            Action::Button(Button::R2) => &[P::RightTrigger],
            // Too easy to press by accident.
            Action::Settings | Action::Quit => &[],
        }
    }
}

/// What triggers an action of a player. Keys go by the name the backend gives
/// them; the gamepad is the player's own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Binding {
    /// Counted from 0.
    pub player: usize,
    pub action: Action,
    pub keys: Vec<String>,
    pub pad: Vec<PadInput>,
}

/// The bindings of all players, one player after the other. Actions that are
/// not buttons belong to the first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bindings(pub Vec<Binding>);

impl Bindings {
    pub fn defaults(controller: &Controller) -> Bindings {
        let mut all = vec![];
        for (player, buttons) in controller.players.iter().enumerate() {
            let other: &[Action] = if player == 0 { &[Action::Settings, Action::Quit] } else { &[] };
            for action in buttons.iter().map(|&b| Action::Button(b)).chain(other.iter().copied()) {
                // Everyone has a gamepad, but there is only one keyboard.
                let keys = if player == 0 { action.default_keys() } else { &[] };
                let mut pad = action.default_pad().to_vec();
                // With a second pair of shoulder buttons, the triggers are theirs.
                if matches!(action, Action::Button(Button::L | Button::R)) && buttons.contains(&Button::L2) {
                    pad.retain(|p| !matches!(p, PadInput::LeftTrigger | PadInput::RightTrigger));
                }
                if action == Action::Button(Button::A) && !buttons.contains(&Button::B) {
                    // The only button should be the one under the thumb.
                    pad.push(PadInput::South);
                }
                all.push(Binding { player, action, keys: keys.iter().map(|k| k.to_string()).collect(), pad });
            }
        }
        Bindings(all)
    }

    /// Read the section of a platform. `key_name` turns a key name from the
    /// file into the backend's spelling, or `None` if there is no such key.
    /// Without a file, these are the defaults.
    pub fn load(
        path: &Path,
        controller: &Controller,
        key_name: impl Fn(&str) -> Option<String>,
    ) -> Result<Bindings, String> {
        let fail = |e: String| format!("{}: {e}", path.display());
        let mut bindings = Bindings::defaults(controller);
        let document = Value::Object(read(path)?);
        for player in 0..controller.players.len() {
            let names = section(controller, player);
            if let Some(keys) = find(&document, &names, "keys").map_err(fail)? {
                for (name, list) in keys {
                    let b = bindings.named(controller, player, name).map_err(fail)?;
                    b.keys = parse_list(name, list, "key", &key_name).map_err(fail)?;
                }
            }
            if let Some(pad) = find(&document, &names, "pad").map_err(fail)? {
                for (name, list) in pad {
                    let b = bindings.named(controller, player, name).map_err(fail)?;
                    b.pad = parse_list(name, list, "gamepad button", PadInput::parse).map_err(fail)?;
                }
            }
        }
        Ok(bindings)
    }

    fn named(&mut self, controller: &Controller, player: usize, name: &str) -> Result<&mut Binding, String> {
        let found = self.0.iter_mut().find(|b| b.player == player && b.action.name().eq_ignore_ascii_case(name));
        found.ok_or_else(|| match player {
            0 => format!("{} has no {name:?}", controller.name),
            _ => format!("{} has no {name:?} for player {}", controller.name, player + 1),
        })
    }

    /// Write the section of a platform and keep the rest of the file.
    pub fn save(&self, path: &Path, controller: &Controller) -> Result<(), String> {
        let mut document = read(path)?;
        for player in 0..controller.players.len() {
            let mut at = &mut document;
            for name in section(controller, player) {
                let next = at.entry(name.clone()).or_insert_with(|| json!({}));
                at = next.as_object_mut().ok_or_else(|| format!("{}: {name:?} must be an object", path.display()))?;
            }
            let own = || self.0.iter().filter(|b| b.player == player);
            at.insert("keys".into(), own().map(|b| (b.action.name(), json!(b.keys))).collect());
            let names = |b: &Binding| b.pad.iter().map(|p| p.name()).collect::<Vec<_>>();
            at.insert("pad".into(), own().map(|b| (b.action.name(), json!(names(b)))).collect());
        }
        write(path, document)
    }

    /// Bind a key to one action only, taking it away from any other.
    pub fn bind_key(&mut self, row: usize, key: &str) {
        for b in &mut self.0 {
            b.keys.retain(|k| k != key);
        }
        self.0[row].keys.push(key.into());
    }

    /// The same for the gamepad of the player the row belongs to.
    pub fn bind_pad(&mut self, row: usize, input: PadInput) {
        let player = self.0[row].player;
        for b in self.0.iter_mut().filter(|b| b.player == player) {
            b.pad.retain(|p| *p != input);
        }
        self.0[row].pad.push(input);
    }
}

/// Whether the performance display is on. It is one setting for all platforms.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn load_hud(path: &Path) -> Result<bool, String> {
    match read(path)?.get("hud") {
        None => Ok(false),
        Some(v) => v.as_bool().ok_or_else(|| format!("{}: \"hud\" must be true or false", path.display())),
    }
}

/// Write it and keep the rest of the file.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn save_hud(path: &Path, on: bool) -> Result<(), String> {
    let mut document = read(path)?;
    // Do not add to a file what goes without saying.
    if on || document.contains_key("hud") {
        document.insert("hud".into(), on.into());
        write(path, document)?;
    }
    Ok(())
}

fn write(path: &Path, document: Map<String, Value>) -> Result<(), String> {
    let text = format!("{:#}\n", Value::Object(document));
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Where in the file the settings of a player are.
fn section(controller: &Controller, player: usize) -> Vec<String> {
    let mut names = vec!["platforms".to_string(), controller.id.into()];
    if player > 0 {
        names.push(format!("player{}", player + 1));
    }
    names
}

/// An object in a section, if both exist.
fn find<'a>(document: &'a Value, section: &[String], name: &str) -> Result<Option<&'a Map<String, Value>>, String> {
    let mut at = document;
    for name in section.iter().map(String::as_str).chain([name]) {
        match at.get(name) {
            None => return Ok(None),
            Some(v) if v.is_object() => at = v,
            Some(_) => return Err(format!("{name:?} must be an object")),
        }
    }
    Ok(at.as_object())
}

fn parse_list<T: PartialEq>(
    name: &str,
    list: &Value,
    what: &str,
    parse: impl Fn(&str) -> Option<T>,
) -> Result<Vec<T>, String> {
    let mut out = vec![];
    for item in list.as_array().ok_or_else(|| format!("{name:?} must be a list of {what}s"))? {
        let item = item.as_str().and_then(&parse);
        let item = item.ok_or_else(|| format!("{name:?} has an unknown {what} in {list}"))?;
        if !out.contains(&item) {
            out.push(item);
        }
    }
    Ok(out)
}
/// The whole settings file; empty if there is none.
fn read(path: &Path) -> Result<Map<String, Value>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    // Some Windows editors start the file with a byte order mark.
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const PAD: Controller =
        Controller { id: "pad", name: "Pad", players: &[&[Button::A, Button::B, Button::Select], &[Button::A]] };

    /// A settings file that is deleted at the end of a test.
    struct File(std::path::PathBuf);
    impl File {
        fn new(name: &str, text: &str) -> File {
            let path = std::env::temp_dir().join(format!("lift-runtime-{}-{name}.json", std::process::id()));
            std::fs::write(&path, text).unwrap();
            File(path)
        }
        fn load(&self) -> Result<Bindings, String> {
            Bindings::load(&self.0, &PAD, |k| (k != "Nope").then(|| k.to_uppercase()))
        }
    }
    impl Drop for File {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn missing_file_means_defaults() {
        let b = Bindings::load(Path::new("no/such/settings.json"), &PAD, |_| None).unwrap();
        assert_eq!(b, Bindings::defaults(&PAD));
        assert_eq!(b.0[2].keys, ["Backspace", "RightShift"]);
        assert_eq!(b.0[0].pad, [PadInput::East]);
        assert_eq!(b.0.len(), 6);
        assert_eq!((b.0[5].player, b.0[5].keys.len()), (1, 0));
        assert_eq!(b.0[5].pad, [PadInput::East, PadInput::South], "the only button");
    }

    #[test]
    fn file_overrides_what_it_lists() {
        let f = File::new("override", "\u{feff}{\"platforms\":{\"pad\":{\"keys\":{\"a\":[\"q\",\"Q\"],\"Quit\":[]}}}}");
        let b = f.load().unwrap();
        assert_eq!(b.0[0].keys, ["Q"]);
        assert_eq!(b.0[1].keys, ["Z"]);
        assert!(b.0[4].keys.is_empty());
        assert_eq!(b.0[0].pad, [PadInput::East], "older files say nothing about gamepads");
    }

    #[test]
    fn players_have_their_own_section() {
        let text =
            r#"{"platforms":{"pad":{"pad":{"B":[]},"player2":{"keys":{"A":["K"]},"pad":{"a":["leftTrigger"]}}}}}"#;
        let b = File::new("players", text).load().unwrap();
        assert_eq!((&b.0[0].keys[0][..], &b.0[1].pad[..]), ("X", &[][..]));
        assert_eq!((&b.0[5].keys[0][..], &b.0[5].pad[..]), ("K", &[PadInput::LeftTrigger][..]));
        for (section, message) in [
            (r#"{"player2":{"keys":{"B":["K"]}}}"#, "Pad has no \"B\" for player 2"),
            (r#"{"pad":{"A":["Nose"]}}"#, "unknown gamepad button"),
            (r#"{"player2":[]}"#, "must be an object"),
        ] {
            let f = File::new("players", &format!(r#"{{"platforms":{{"pad":{section}}}}}"#));
            let e = f.load().unwrap_err();
            assert!(e.contains(message), "{e}");
        }
    }

    #[test]
    fn mistakes_are_reported() {
        for (keys, message) in [
            (r#"{"A":["Nope"]}"#, "unknown key"),
            (r#"{"A":"X"}"#, "must be a list"),
            (r#"{"Y":["X"]}"#, "Pad has no \"Y\""),
            ("[]", "must be an object"),
            ("{", "line 1"),
        ] {
            let f = File::new("mistake", &format!(r#"{{"platforms":{{"pad":{{"keys":{keys}}}}}}}"#));
            let e = f.load().unwrap_err();
            assert!(e.contains(message), "{e}");
        }
    }

    #[test]
    fn saving_keeps_the_rest_of_the_file() {
        let f = File::new("save", r#"{"other":1,"platforms":{"nds":{"keys":{"A":["K"]}},"pad":{"x":2}}}"#);
        let mut b = Bindings::defaults(&PAD);
        b.bind_key(5, "Z");
        assert!(b.0[1].keys.is_empty(), "the key moved to the other player");
        b.bind_pad(0, PadInput::South);
        assert!(b.0[1].pad.is_empty(), "the button moved");
        assert!(b.0[5].pad.contains(&PadInput::South), "that is another gamepad");
        b.save(&f.0, &PAD).unwrap();
        let loaded = f.load().unwrap();
        assert_eq!(loaded.0[5], b.0[5]);
        assert_eq!(loaded.0[0].pad, [PadInput::East, PadInput::South]);
        let v = Value::Object(read(&f.0).unwrap());
        assert_eq!((&v["other"], &v["platforms"]["pad"]["x"]), (&json!(1), &json!(2)));
        assert_eq!(v["platforms"]["nds"]["keys"]["A"][0], "K");
    }

    #[test]
    fn the_performance_display() {
        let f = File::new("hud", r#"{"other":1}"#);
        assert_eq!(load_hud(&f.0), Ok(false));
        save_hud(&f.0, false).unwrap();
        assert_eq!(std::fs::read_to_string(&f.0).unwrap(), r#"{"other":1}"#);
        save_hud(&f.0, true).unwrap();
        Bindings::defaults(&PAD).save(&f.0, &PAD).unwrap();
        assert_eq!(load_hud(&f.0), Ok(true));
        save_hud(&f.0, false).unwrap();
        assert_eq!(load_hud(&f.0), Ok(false));
        assert_eq!(read(&f.0).unwrap()["other"], 1);
        let bad = File::new("hud-bad", r#"{"hud":"yes"}"#);
        assert!(load_hud(&bad.0).unwrap_err().contains("true or false"));
    }

    #[test]
    fn a_broken_file_is_not_overwritten() {
        let f = File::new("broken", "{ oops");
        assert!(Bindings::defaults(&PAD).save(&f.0, &PAD).is_err());
        assert_eq!(std::fs::read_to_string(&f.0).unwrap(), "{ oops");
    }
}
