//! Key bindings and the `settings.json` they are kept in.
//!
//! ```json
//! { "platforms": { "gba": { "keys": { "A": ["X"], "Select": ["Backspace", "RightShift"] } } } }
//! ```
//!
//! Every guest platform has its own section, so programs for different ones
//! can share a file. Actions that are not listed keep their default keys, and
//! an empty list leaves an action without any.

use crate::host::Button;
use serde_json::{json, Map, Value};
use std::io::ErrorKind;
use std::path::Path;

/// The controller of a guest platform.
#[derive(Clone, Copy, Debug)]
pub struct Controller {
    /// Names the platform's section in the settings file.
    pub id: &'static str,
    /// Shown to the user.
    pub name: &'static str,
    /// The buttons it has, in the order they are listed to the user.
    pub buttons: &'static [Button],
}

/// Something a key can be bound to.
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
            Action::Settings => &["F1"],
            Action::Quit => &["Escape"],
        }
    }
}

/// Which keys trigger which action. Keys go by the name the backend gives them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bindings(pub Vec<(Action, Vec<String>)>);

impl Bindings {
    pub fn defaults(controller: &Controller) -> Bindings {
        let buttons = controller.buttons.iter().map(|&b| Action::Button(b));
        let actions = buttons.chain([Action::Settings, Action::Quit]);
        Bindings(actions.map(|a| (a, a.default_keys().iter().map(|k| k.to_string()).collect())).collect())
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
        let document = read(path)?;
        let mut section = &Value::Object(document);
        for name in ["platforms", controller.id, "keys"] {
            match section.get(name) {
                None => return Ok(bindings),
                Some(v) if v.is_object() => section = v,
                Some(_) => return Err(fail(format!("{name:?} must be an object"))),
            }
        }
        for (name, keys) in section.as_object().into_iter().flatten() {
            let (_, bound) = bindings
                .0
                .iter_mut()
                .find(|(a, _)| a.name().eq_ignore_ascii_case(name))
                .ok_or_else(|| fail(format!("{} has no {name:?}", controller.name)))?;
            let list = keys.as_array().ok_or_else(|| fail(format!("{name:?} must be a list of keys")))?;
            bound.clear();
            for key in list {
                let key = key.as_str().and_then(&key_name);
                let key = key.ok_or_else(|| fail(format!("{name:?} has an unknown key in {keys}")))?;
                if !bound.contains(&key) {
                    bound.push(key);
                }
            }
        }
        Ok(bindings)
    }

    /// Write the section of a platform and keep the rest of the file.
    pub fn save(&self, path: &Path, controller: &Controller) -> Result<(), String> {
        let mut document = read(path)?;
        let mut section = &mut document;
        for name in ["platforms", controller.id] {
            let next = section.entry(name).or_insert_with(|| json!({}));
            section = next.as_object_mut().ok_or_else(|| format!("{}: {name:?} must be an object", path.display()))?;
        }
        section.insert("keys".into(), self.0.iter().map(|(a, keys)| (a.name(), json!(keys))).collect());
        let text = format!("{:#}\n", Value::Object(document));
        std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
    }

    pub fn keys(&self, row: usize) -> &[String] {
        &self.0[row].1
    }

    /// Bind a key to one action only, taking it away from any other.
    pub fn bind(&mut self, row: usize, key: &str) {
        for (_, keys) in &mut self.0 {
            keys.retain(|k| k != key);
        }
        self.0[row].1.push(key.into());
    }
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

    pub const PAD: Controller = Controller { id: "pad", name: "Pad", buttons: &[Button::A, Button::B, Button::Select] };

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
        assert_eq!(b.keys(2), ["Backspace", "RightShift"]);
    }

    #[test]
    fn file_overrides_what_it_lists() {
        let f = File::new("override", "\u{feff}{\"platforms\":{\"pad\":{\"keys\":{\"a\":[\"q\",\"Q\"],\"Quit\":[]}}}}");
        let b = f.load().unwrap();
        assert_eq!(b.keys(0), ["Q"]);
        assert_eq!(b.keys(1), ["Z"]);
        assert!(b.keys(4).is_empty());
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
        b.bind(0, "Z");
        assert!(b.keys(1).is_empty(), "the key moved");
        b.save(&f.0, &PAD).unwrap();
        assert_eq!(f.load().unwrap().keys(0), ["X", "Z"]);
        let v = Value::Object(read(&f.0).unwrap());
        assert_eq!((&v["other"], &v["platforms"]["pad"]["x"]), (&json!(1), &json!(2)));
        assert_eq!(v["platforms"]["nds"]["keys"]["A"][0], "K");
    }

    #[test]
    fn a_broken_file_is_not_overwritten() {
        let f = File::new("broken", "{ oops");
        assert!(Bindings::defaults(&PAD).save(&f.0, &PAD).is_err());
        assert_eq!(std::fs::read_to_string(&f.0).unwrap(), "{ oops");
    }
}
