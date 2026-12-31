//! Modal dialogs from the program's templates. The page draws them, and what is
//! clicked goes to the program's own dialog procedure as `WM_COMMAND`.

use crate::core::{alloc, call, cstr, free, global, read, write};
use crate::host;
use crate::user;
use std::collections::BTreeMap;

/// A `WS_*` style.
const VISIBLE: u32 = 0x1000_0000;
const DISABLED: u32 = 0x0800_0000;
const GROUP: u32 = 0x0002_0000;

struct Control {
    window: u32,
    id: u32,
    /// The ordinal or name of its class.
    class: String,
    style: u32,
    text: String,
    checked: u32,
    /// In dialog units.
    area: [i32; 4],
}

impl Control {
    fn button(&self) -> Option<u32> {
        (self.class == "button").then_some(self.style & 15)
    }
    fn radio(&self) -> bool {
        matches!(self.button(), Some(4 | 9))
    }
    fn check(&self) -> bool {
        matches!(self.button(), Some(2 | 3 | 5 | 6))
    }
    fn kind(&self) -> &'static str {
        match self.button() {
            Some(1 | 15) => "default",
            Some(7) => "group",
            Some(_) if self.radio() => "radio",
            Some(_) if self.check() => "check",
            Some(_) => "button",
            None if self.class == "msctls_progress32" => "progress",
            None => "text",
        }
    }
}

struct Dialog {
    title: String,
    size: [i32; 2],
    controls: Vec<Control>,
    result: Option<u32>,
    /// What was clicked and not yet told to the program.
    clicked: Vec<u32>,
}

fn dialogs() -> &'static mut BTreeMap<u32, Dialog> {
    global!(DIALOGS: BTreeMap<u32, Dialog> = BTreeMap::new())
}
/// The dialogs that are open, the one in front last.
fn open() -> &'static mut Vec<u32> {
    global!(OPEN: Vec<u32> = Vec::new())
}

/// Reading a template.
struct Template {
    start: u32,
    at: u32,
}

impl Template {
    fn word(&mut self) -> u32 {
        let v = read::<u16>(self.at);
        self.at += 2;
        v as u32
    }
    fn long(&mut self) -> u32 {
        let low = self.word();
        low | self.word() << 16
    }
    fn short(&mut self) -> i32 {
        self.word() as u16 as i16 as i32
    }
    /// A string, or a number that stands for one.
    fn name(&mut self) -> String {
        match self.word() {
            0 => String::new(),
            0xffff => format!("#{}", self.word()),
            first => {
                let mut all = vec![first as u16];
                loop {
                    match self.word() {
                        0 => return String::from_utf16_lossy(&all),
                        c => all.push(c as u16),
                    }
                }
            }
        }
    }
    fn align(&mut self) {
        self.at = self.start + (self.at - self.start).next_multiple_of(4);
    }
}

/// `DLGTEMPLATE` or `DLGTEMPLATEEX`.
fn parse(at: u32) -> Dialog {
    let mut t = Template { start: at, at };
    let extended = read::<u16>(at) == 1 && read::<u16>(at + 2) == 0xffff;
    let style = if extended {
        t.at += 12;
        t.long()
    } else {
        let style = t.long();
        t.long();
        style
    };
    let count = t.word();
    let [_, _, width, height] = std::array::from_fn(|_| t.short());
    t.name();
    t.name();
    let title = t.name();
    // `DS_SETFONT`.
    if style & 0x40 != 0 {
        t.at += if extended { 6 } else { 2 };
        t.name();
    }
    let controls = (0..count)
        .map(|_| {
            t.align();
            if extended {
                t.at += 4;
            }
            let (first, second) = (t.long(), t.long());
            // The extended one has the extended style first.
            let style = if extended { second } else { first };
            let area = std::array::from_fn(|_| t.short());
            let id = if extended { t.long() } else { t.word() };
            let class = match t.name().as_str() {
                "#128" => "button".into(),
                "#129" => "edit".into(),
                "#130" => "static".into(),
                other => other.to_ascii_lowercase(),
            };
            let text = t.name();
            let extra = t.word();
            t.at += extra;
            Control { window: 0, id, class, style, text, checked: 0, area }
        })
        .collect();
    Dialog { title, size: [width, height], controls, result: None, clicked: Vec::new() }
}

fn quoted(to: &mut String, text: &str) {
    to.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                to.push('\\');
                to.push(c);
            }
            c if c < ' ' => to.push_str(&format!("\\u{:04x}", c as u32)),
            c => to.push(c),
        }
    }
    to.push('"');
}

/// Tell the page what the dialog in front is like, or that there is none.
fn show() {
    let mut s = String::new();
    if let Some(d) = open().last().and_then(|w| dialogs().get(w)) {
        s.push_str("{\"title\":");
        quoted(&mut s, &d.title);
        s.push_str(&format!(",\"width\":{},\"height\":{},\"controls\":[", d.size[0], d.size[1]));
        let shown = d.controls.iter().filter(|c| c.style & VISIBLE != 0);
        for (i, c) in shown.enumerate() {
            let [x, y, w, h] = c.area;
            s.push_str(if i == 0 { "{" } else { ",{" });
            s.push_str(&format!(
                "\"id\":{},\"kind\":\"{}\",\"x\":{x},\"y\":{y},\"w\":{w},\"h\":{h},\"checked\":{},\"enabled\":{},\"text\":",
                c.id,
                c.kind(),
                c.checked != 0,
                c.style & DISABLED == 0
            ));
            quoted(&mut s, &c.text);
            s.push('}');
        }
        s.push_str("]}");
    }
    unsafe { host::blw_dialog(s.as_ptr(), s.len()) }
}

/// The page saw a click on the control of this number in the dialog in front.
pub fn clicked(id: u32) {
    if let Some(d) = open().last().and_then(|w| dialogs().get_mut(w)) {
        d.clicked.push(id);
    }
}

/// Give a radio button the mark that its group had.
fn choose(d: &mut Dialog, at: usize) {
    let first = (0..=at).rev().find(|&i| d.controls[i].style & GROUP != 0).unwrap_or(0);
    let end = (at + 1..d.controls.len()).find(|&i| d.controls[i].style & GROUP != 0).unwrap_or(d.controls.len());
    for i in first..end {
        if d.controls[i].radio() {
            d.controls[i].checked = (i == at) as u32;
        }
    }
}

fn command(window: u32, procedure: u32, id: u32) {
    let Some(d) = dialogs().get_mut(&window) else { return };
    let mut from = 0;
    if let Some(at) = d.controls.iter().position(|c| c.id == id) {
        let c = &mut d.controls[at];
        from = c.window;
        match c.button() {
            // Those that mark themselves.
            Some(3 | 6) => c.checked ^= 1,
            Some(9) => choose(d, at),
            _ => {}
        }
    }
    call(procedure, &[window, 0x111, id & 0xffff, from]);
}

fn run(module: u32, name: u32, procedure: u32, parameter: u32, wide: bool) -> i32 {
    let find = if wide { crate::kernel::x_FindResourceW } else { crate::kernel::x_FindResourceA };
    let entry = find(module, name, 5);
    if entry == 0 || procedure == 0 {
        return -1;
    }
    let mut d = parse(crate::kernel::x_LoadResource(module, entry));
    let window = user::make(procedure, 0, d.size);
    for c in &mut d.controls {
        c.window = user::make(0, window, [c.area[2], c.area[3]]);
    }
    let first = d.controls.first().map_or(0, |c| c.window);
    dialogs().insert(window, d);
    open().push(window);
    // `WM_INITDIALOG`.
    call(procedure, &[window, 0x110, first, parameter]);
    let mut changed = true;
    let result = loop {
        let Some(d) = dialogs().get_mut(&window) else { break 0 };
        if let Some(result) = d.result {
            break result;
        }
        if changed {
            show();
        }
        user::pump();
        let clicked = std::mem::take(&mut dialogs().get_mut(&window).map(|d| std::mem::take(&mut d.clicked)));
        changed = false;
        for id in clicked.into_iter().flatten() {
            command(window, procedure, id);
            changed = true;
        }
        crate::kernel::x_Sleep(10);
    };
    let d = dialogs().remove(&window);
    open().retain(|&w| w != window);
    for c in d.into_iter().flat_map(|d| d.controls) {
        user::forget(c.window);
    }
    user::forget(window);
    show();
    result as i32
}

//= i32 DialogBoxParamW(ptr, ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_DialogBoxParamW(module: u32, name: u32, _parent: u32, procedure: u32, parameter: u32) -> i32 {
    run(module, name, procedure, parameter, true)
}
//= i32 DialogBoxParamA(ptr, ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_DialogBoxParamA(module: u32, name: u32, _parent: u32, procedure: u32, parameter: u32) -> i32 {
    run(module, name, procedure, parameter, false)
}
//= i32 EndDialog(i32, i32)
#[no_mangle]
pub extern "C" fn x_EndDialog(dialog: u32, result: u32) -> i32 {
    dialogs().get_mut(&dialog).map(|d| d.result = Some(result)).is_some() as i32
}

fn control(window: u32) -> Option<(&'static mut Dialog, usize)> {
    dialogs().values_mut().find_map(|d| {
        let at = d.controls.iter().position(|c| c.window == window)?;
        Some((d, at))
    })
}

//= i32 GetDlgItem(i32, i32)
#[no_mangle]
pub extern "C" fn x_GetDlgItem(dialog: u32, id: u32) -> i32 {
    let found = dialogs().get(&dialog).and_then(|d| d.controls.iter().find(|c| c.id == id));
    found.map_or(0, |c| c.window as i32)
}
//= i32 GetDlgCtrlID(i32)
#[no_mangle]
pub extern "C" fn x_GetDlgCtrlID(window: u32) -> i32 {
    control(window).map_or(0, |(d, at)| d.controls[at].id as i32)
}

/// Change the words of a control. False if the window is not one.
pub fn set_text(window: u32, text: u32) -> bool {
    let Some((d, at)) = control(window) else {
        return false;
    };
    d.controls[at].text = if text == 0 { String::new() } else { String::from_utf8_lossy(cstr(text)).into_owned() };
    true
}
//= i32 SetDlgItemTextA(i32, i32, ptr)
//= i32 SetDlgItemTextW(i32, i32, wstr) = x_SetDlgItemTextA
#[no_mangle]
pub extern "C" fn x_SetDlgItemTextA(dialog: u32, id: u32, text: u32) -> i32 {
    set_text(x_GetDlgItem(dialog, id) as u32, text) as i32
}
//= i32 SetDlgItemInt(i32, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_SetDlgItemInt(dialog: u32, id: u32, value: u32, signed: i32) -> i32 {
    let mut text = if signed != 0 { (value as i32).to_string() } else { value.to_string() };
    text.push('\0');
    let at = alloc(text.len() as u32);
    crate::core::bytes(at, text.len() as u32).copy_from_slice(text.as_bytes());
    let done = x_SetDlgItemTextA(dialog, id, at);
    free(at);
    done
}

fn next(dialog: u32, from: u32, back: i32) -> i32 {
    let Some(d) = dialogs().get(&dialog) else { return 0 };
    let n = d.controls.len();
    if n == 0 {
        return 0;
    }
    let at = d.controls.iter().position(|c| c.window == from).unwrap_or(0);
    let to = if back != 0 { (at + n - 1) % n } else { (at + 1) % n };
    d.controls[to].window as i32
}
//= i32 GetNextDlgTabItem(i32, i32, i32)
//= i32 GetNextDlgGroupItem(i32, i32, i32) = x_GetNextDlgTabItem
#[no_mangle]
pub extern "C" fn x_GetNextDlgTabItem(dialog: u32, from: u32, back: i32) -> i32 {
    next(dialog, from, back)
}

pub fn owns(window: u32) -> bool {
    control(window).is_some()
}

/// A message to a control of a dialog.
pub fn message(window: u32, message: u32, w: u32, l: u32) -> u32 {
    let Some((d, at)) = control(window) else { return 0 };
    match message {
        // `WM_SETTEXT`.
        0xc => {
            set_text(window, l);
            1
        }
        // `BM_GETCHECK` and `BM_SETCHECK`.
        0xf0 => d.controls[at].checked,
        0xf1 => {
            d.controls[at].checked = w;
            0
        }
        // `BM_CLICK`.
        0xf5 => {
            d.clicked.push(d.controls[at].id);
            0
        }
        // `WM_GETTEXTLENGTH`.
        0xe => d.controls[at].text.len() as u32,
        // `WM_GETTEXT`.
        0xd if w > 0 => {
            let text = &d.controls[at].text.as_bytes()[..d.controls[at].text.len().min(w as usize - 1)];
            crate::core::bytes(l, text.len() as u32).copy_from_slice(text);
            write(l + text.len() as u32, 0u8);
            text.len() as u32
        }
        _ => 0,
    }
}
