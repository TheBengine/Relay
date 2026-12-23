// SPDX-License-Identifier: AGPL-3.0-or-later

//! The part of the npm package `combokeys` that the shortcuts use: single combinations, on keydown and keyup.

use std::cell::RefCell;
use std::rc::Rc;
use view::web::KeyboardEvent;
use view::Listener;

type Run = Rc<dyn Fn(&KeyboardEvent)>;

struct Bound {
    combination: String,
    key: String,
    modifiers: Vec<&'static str>,
    /// `keydown` or `keyup`.
    action: &'static str,
    run: Run,
}

/// Listens on the whole page, after everything in it.
pub struct Combokeys {
    bound: Rc<RefCell<Vec<Bound>>>,
    _listeners: [Listener; 2],
}

impl Combokeys {
    pub fn new() -> Self {
        let bound: Rc<RefCell<Vec<Bound>>> = Rc::default();
        let listen = |kind: &'static str| {
            let bound = bound.clone();
            let page = view::dom::document().document_element();
            let page = page.map(Into::into).unwrap_or_else(|| view::web::EventTarget::from(view::dom::document()));
            Listener::new(&page, kind, move |event: KeyboardEvent| {
                let Some(key) = character_from_event(event.which()) else { return };
                let mut held = event_modifiers(&event);
                if kind == "keyup" {
                    held = modifier(&key).map_or(held, |own| vec![own]);
                }
                let matching: Vec<Run> = {
                    let bound = bound.borrow();
                    let fits = |one: &&Bound| one.key == key && one.action == kind && one.modifiers == held;
                    bound.iter().filter(fits).map(|one| one.run.clone()).collect()
                };
                matching.iter().for_each(|run| run(&event));
            })
        };
        let _listeners = [listen("keydown"), listen("keyup")];
        Self { bound, _listeners }
    }

    /// The same combination bound again takes the place of the first.
    pub fn bind(&self, combination: &str, action: &'static str, run: impl Fn(&KeyboardEvent) + 'static) {
        let (key, modifiers) = key_info(combination);
        let mut bound = self.bound.borrow_mut();
        bound.retain(|one| one.combination != combination || one.action != action);
        bound.push(Bound { combination: combination.to_owned(), key, modifiers, action, run: Rc::new(run) });
    }

    pub fn reset(&self) {
        self.bound.borrow_mut().clear();
    }
}

fn modifier(key: &str) -> Option<&'static str> {
    ["alt", "ctrl", "meta", "shift"].into_iter().find(|one| *one == key)
}

fn event_modifiers(event: &KeyboardEvent) -> Vec<&'static str> {
    let held = [
        (event.alt_key(), "alt"),
        (event.ctrl_key(), "ctrl"),
        (event.meta_key(), "meta"),
        (event.shift_key(), "shift"),
    ];
    held.into_iter().filter(|(held, _)| *held).map(|(_, name)| name).collect()
}

/// `getKeyInfo`: the last key and the sorted modifiers.
fn key_info(combination: &str) -> (String, Vec<&'static str>) {
    let keys: Vec<&str> = if combination == "+" { vec!["+"] } else { combination.split('+').collect() };
    let mut modifiers = Vec::new();
    let mut last = String::new();
    for key in keys {
        let key = match key {
            "option" => "alt",
            "command" => "meta",
            "return" => "enter",
            "escape" => "esc",
            "mod" if ui::utils::platform_helpers::is_apple_platform() => "meta",
            "mod" => "ctrl",
            key => key,
        };
        let key = match without_shift(key) {
            Some(key) => {
                modifiers.push("shift");
                key
            }
            None => key,
        };
        modifiers.extend(modifier(key));
        last = key.to_owned();
    }
    modifiers.sort_unstable();
    (last, modifiers)
}

/// The key that writes this sign with Shift, on an American keyboard.
fn without_shift(sign: &str) -> Option<&'static str> {
    const SIGNS: [(&str, &str); 21] = [
        ("~", "`"),
        ("!", "1"),
        ("@", "2"),
        ("#", "3"),
        ("$", "4"),
        ("%", "5"),
        ("^", "6"),
        ("&", "7"),
        ("*", "8"),
        ("(", "9"),
        (")", "0"),
        ("_", "-"),
        ("+", "="),
        (":", ";"),
        ("\"", "'"),
        ("<", ","),
        (">", "."),
        ("?", "/"),
        ("|", "\\"),
        ("{", "["),
        ("}", "]"),
    ];
    SIGNS.iter().find(|(with, _)| *with == sign).map(|(_, without)| *without)
}

fn character_from_event(which: u32) -> Option<String> {
    let known = match which {
        8 => "backspace",
        9 => "tab",
        13 => "enter",
        16 => "shift",
        17 => "ctrl",
        18 => "alt",
        20 => "capslock",
        27 => "esc",
        32 => "space",
        33 => "pageup",
        34 => "pagedown",
        35 => "end",
        36 => "home",
        37 => "left",
        38 => "up",
        39 => "right",
        40 => "down",
        45 => "ins",
        46 => "del",
        91 | 93 | 224 => "meta",
        106 => "*",
        107 | 187 => "plus",
        173 | 189 => "minus",
        109 => "-",
        110 | 190 => ".",
        111 | 191 => "/",
        186 => ";",
        188 => ",",
        192 => "`",
        219 => "[",
        220 => "\\",
        221 => "]",
        222 => "'",
        112..=130 => return Some(format!("f{}", which - 111)),
        96..=105 => return Some((which - 96).to_string()),
        _ => return char::from_u32(which).map(|sign| sign.to_lowercase().collect()),
    };
    Some(known.to_owned())
}
