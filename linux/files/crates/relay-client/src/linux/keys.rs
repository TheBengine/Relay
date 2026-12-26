//! Is the push-to-talk key held? Relay asks for the state of that one key and
//! never listens to what is typed.
//!
//! In an X11 session the display server answers. A Wayland desktop answers
//! nobody, so there the key is a shortcut the desktop knows Relay by (the
//! person can change it in the desktop's own settings), and while Relay's
//! window is in front the window itself tells.
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
        Once, OnceLock,
    },
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection as _,
    protocol::{xinput::ConnectionExt as _, xproto::ConnectionExt as _},
};

/// A key by its Windows number (as Relay saves it), its number on Linux, the
/// name a page has for it and the name shortcuts have for it.
struct Key {
    number: i32,
    code: u8,
    page: &'static str,
    shortcut: &'static str,
}

const fn key(number: i32, code: u8, page: &'static str, shortcut: &'static str) -> Key {
    Key { number, code, page, shortcut }
}

#[rustfmt::skip]
const KEYS: &[Key] = &[
    key(0x20, 57, "Space", "space"), key(0xA2, 29, "ControlLeft", "Control_L"), key(0xA3, 97, "ControlRight", "Control_R"),
    key(0xA4, 56, "AltLeft", "Alt_L"), key(0xA5, 100, "AltRight", "Alt_R"), key(0xA0, 42, "ShiftLeft", "Shift_L"),
    key(0xA1, 54, "ShiftRight", "Shift_R"), key(0x14, 58, "CapsLock", "Caps_Lock"), key(0x09, 15, "Tab", "Tab"),
    key(0xC0, 41, "Backquote", "grave"), key(0x2D, 110, "Insert", "Insert"), key(0x2E, 111, "Delete", "Delete"),
    key(0x24, 102, "Home", "Home"), key(0x23, 107, "End", "End"), key(0x21, 104, "PageUp", "Page_Up"),
    key(0x22, 109, "PageDown", "Page_Down"), key(0x91, 70, "ScrollLock", "Scroll_Lock"), key(0x13, 119, "Pause", "Pause"),
    key(0x31, 2, "Digit1", "1"), key(0x32, 3, "Digit2", "2"), key(0x33, 4, "Digit3", "3"), key(0x34, 5, "Digit4", "4"),
    key(0x35, 6, "Digit5", "5"), key(0x36, 7, "Digit6", "6"), key(0x37, 8, "Digit7", "7"), key(0x38, 9, "Digit8", "8"),
    key(0x39, 10, "Digit9", "9"), key(0x30, 11, "Digit0", "0"),
    key(0x41, 30, "KeyA", "a"), key(0x42, 48, "KeyB", "b"), key(0x43, 46, "KeyC", "c"), key(0x44, 32, "KeyD", "d"),
    key(0x45, 18, "KeyE", "e"), key(0x46, 33, "KeyF", "f"), key(0x47, 34, "KeyG", "g"), key(0x48, 35, "KeyH", "h"),
    key(0x49, 23, "KeyI", "i"), key(0x4A, 36, "KeyJ", "j"), key(0x4B, 37, "KeyK", "k"), key(0x4C, 38, "KeyL", "l"),
    key(0x4D, 50, "KeyM", "m"), key(0x4E, 49, "KeyN", "n"), key(0x4F, 24, "KeyO", "o"), key(0x50, 25, "KeyP", "p"),
    key(0x51, 16, "KeyQ", "q"), key(0x52, 19, "KeyR", "r"), key(0x53, 31, "KeyS", "s"), key(0x54, 20, "KeyT", "t"),
    key(0x55, 22, "KeyU", "u"), key(0x56, 47, "KeyV", "v"), key(0x57, 17, "KeyW", "w"), key(0x58, 45, "KeyX", "x"),
    key(0x59, 21, "KeyY", "y"), key(0x5A, 44, "KeyZ", "z"),
    key(0x60, 82, "Numpad0", "KP_0"), key(0x61, 79, "Numpad1", "KP_1"), key(0x62, 80, "Numpad2", "KP_2"),
    key(0x63, 81, "Numpad3", "KP_3"), key(0x64, 75, "Numpad4", "KP_4"), key(0x65, 76, "Numpad5", "KP_5"),
    key(0x66, 77, "Numpad6", "KP_6"), key(0x67, 71, "Numpad7", "KP_7"), key(0x68, 72, "Numpad8", "KP_8"),
    key(0x69, 73, "Numpad9", "KP_9"),
    key(0x70, 59, "F1", "F1"), key(0x71, 60, "F2", "F2"), key(0x72, 61, "F3", "F3"), key(0x73, 62, "F4", "F4"),
    key(0x74, 63, "F5", "F5"), key(0x75, 64, "F6", "F6"), key(0x76, 65, "F7", "F7"), key(0x77, 66, "F8", "F8"),
    key(0x78, 67, "F9", "F9"), key(0x79, 68, "F10", "F10"), key(0x7A, 87, "F11", "F11"), key(0x7B, 88, "F12", "F12"),
    key(0x7C, 183, "F13", "F13"), key(0x7D, 184, "F14", "F14"), key(0x7E, 185, "F15", "F15"), key(0x7F, 186, "F16", "F16"),
    key(0x80, 187, "F17", "F17"), key(0x81, 188, "F18", "F18"), key(0x82, 189, "F19", "F19"), key(0x83, 190, "F20", "F20"),
    key(0x84, 191, "F21", "F21"), key(0x85, 192, "F22", "F22"), key(0x86, 193, "F23", "F23"), key(0x87, 194, "F24", "F24"),
];

/// Push to talk, and the key that whispers.
pub(crate) const TALK: usize = 0;
pub(crate) const WHISPER: usize = 1;

#[derive(Default)]
struct Held {
    /// The key that is asked for; 0 is none.
    wanted: AtomicI32,
    /// When it was last asked for, so that nothing is looked up between calls.
    asked: AtomicU64,
    everywhere: AtomicBool,
    in_window: AtomicBool,
}

static HELD: [Held; 2] = [const {
    Held {
        wanted: AtomicI32::new(0),
        asked: AtomicU64::new(0),
        everywhere: AtomicBool::new(false),
        in_window: AtomicBool::new(false),
    }
}; 2];

fn now() -> u64 {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Whether the key is down. Quick enough for the voice thread.
pub(crate) fn down(which: usize, number: i32) -> bool {
    let held = &HELD[which];
    held.asked.store(now(), Ordering::Relaxed);
    if held.wanted.swap(number, Ordering::AcqRel) != number {
        held.everywhere.store(false, Ordering::Release);
        held.in_window.store(false, Ordering::Release);
        tell_window();
        start();
    }
    held.everywhere.load(Ordering::Acquire) || held.in_window.load(Ordering::Acquire)
}

fn find(number: i32) -> Option<&'static Key> {
    KEYS.iter().find(|key| key.number == number)
}

/// The window only reports these keys, by the names a page has for them.
pub(crate) fn tell_window() {
    let codes: Vec<_> = HELD.iter().filter_map(|held| find(held.wanted.load(Ordering::Acquire))).map(|key| key.page).collect();
    super::shell::tell(&serde_json::json!({"op": "keys", "codes": codes}));
}

/// The window says that a key went down or up. No name is all of them: it is
/// no longer in front.
pub(crate) fn from_window(code: &str, down: bool) {
    for held in &HELD {
        if code.is_empty() || find(held.wanted.load(Ordering::Acquire)).is_some_and(|key| key.page == code) {
            held.in_window.store(down, Ordering::Release);
        }
    }
}

fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new().name("relay-keys".into()).spawn(|| {
            let ended = if super::screen::wayland() { shortcuts() } else { display() };
            if let Err(reason) = ended {
                for held in &HELD {
                    held.everywhere.store(false, Ordering::Release);
                }
                log_line!("keys", "push to talk only works in Relay's window: {reason}");
            }
        });
    });
}

fn in_use(held: &Held) -> bool {
    held.wanted.load(Ordering::Acquire) != 0 && now().saturating_sub(held.asked.load(Ordering::Relaxed)) < 500
}

/// X11: asks for the state of the keys while a call wants to know.
fn display() -> Result<(), String> {
    let said = |error: &dyn std::fmt::Display| error.to_string();
    let (connection, screen) = x11rb::connect(None).map_err(|error| said(&error))?;
    let root = connection.setup().roots.get(screen).ok_or("no screen")?.root;
    // Without it only the first buttons of a mouse are known.
    let pointers = connection.xinput_xi_query_version(2, 2).ok().is_some_and(|asked| asked.reply().is_ok());
    // The one pointer that all mice move, always number 2.
    const POINTER: u16 = 2;
    loop {
        if !HELD.iter().any(in_use) {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let keys = connection.query_keymap().map_err(|error| said(&error))?.reply().map_err(|error| said(&error))?.keys;
        for held in &HELD {
            let number = held.wanted.load(Ordering::Acquire);
            let down = match number {
                // The two on the side of a mouse.
                0x05 | 0x06 => {
                    pointers
                        && connection
                            .xinput_xi_query_pointer(root, POINTER)
                            .ok()
                            .and_then(|asked| asked.reply().ok())
                            .and_then(|found| found.buttons.first().copied())
                            .is_some_and(|buttons| buttons & (1 << (number + 3)) != 0)
                }
                // X counts from 8.
                _ => find(number).is_some_and(|key| {
                    let code = usize::from(key.code) + 8;
                    keys[code / 8] & (1 << (code % 8)) != 0
                }),
            };
            held.everywhere.store(down && in_use(held), Ordering::Release);
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

const DESKTOP: &str = "org.freedesktop.portal.Desktop";
const PLACE: &str = "/org/freedesktop/portal/desktop";
const NAMES: [(&str, &str); 2] = [("push-to-talk", "Talk while the key is held"), ("whisper", "Whisper while the key is held")];

type Options<'a> = HashMap<&'a str, zbus::zvariant::Value<'a>>;

/// Wayland: the desktop's own shortcuts, through its portal.
fn shortcuts() -> Result<(), String> {
    use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};
    let said = |error: zbus::Error| error.to_string();
    let connection = zbus::blocking::Connection::session().map_err(said)?;
    // Newer desktops want to know which program asks, to remember its answer.
    let _ = connection.call_method(
        Some(DESKTOP),
        PLACE,
        Some("org.freedesktop.host.portal.Registry"),
        "Register",
        &("relay", Options::new()),
    );
    let portal = zbus::blocking::Proxy::new(&connection, DESKTOP, PLACE, "org.freedesktop.portal.GlobalShortcuts").map_err(said)?;
    portal.get_property::<u32>("version").map_err(|_| "this desktop has no shortcuts for programs".to_owned())?;
    let mut number = 0u32;
    // Each question is answered by a signal on an object of its own.
    let mut answered = |ask: &dyn Fn(&str) -> zbus::Result<OwnedObjectPath>| -> Result<HashMap<String, OwnedValue>, String> {
        number += 1;
        let token = format!("relay{number}");
        let own = connection.unique_name().map(|name| name.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
        let place = format!("/org/freedesktop/portal/desktop/request/{own}/{token}");
        let request = zbus::blocking::Proxy::new(&connection, DESKTOP, place, "org.freedesktop.portal.Request").map_err(said)?;
        let mut answers = request.receive_signal("Response").map_err(said)?;
        ask(&token).map_err(said)?;
        let answer = answers.next().ok_or("no answer")?;
        let (code, results): (u32, HashMap<String, OwnedValue>) = answer.body().deserialize().map_err(said)?;
        (code == 0).then_some(results).ok_or_else(|| "the desktop or the person said no".into())
    };
    let opened = answered(&|token| {
        let options = Options::from([("handle_token", token.into()), ("session_handle_token", "relay".into())]);
        portal.call("CreateSession", &(options,))
    })?;
    let session: String = opened
        .get("session_handle")
        .and_then(|value| value.try_clone().ok())
        .and_then(|value| String::try_from(value).ok())
        .ok_or("no session")?;
    let session = ObjectPath::try_from(session).map_err(|error| error.to_string())?;

    for (signal, down) in [("Activated", true), ("Deactivated", false)] {
        let heard = portal.receive_signal(signal).map_err(said)?;
        std::thread::Builder::new()
            .name("relay-shortcut".into())
            .spawn(move || {
                for message in heard {
                    let body = message.body();
                    let Ok((_, name, _, _)) = body.deserialize::<(ObjectPath, String, u64, HashMap<String, Value>)>() else {
                        continue;
                    };
                    if let Some(which) = NAMES.iter().position(|(own, _)| *own == name) {
                        HELD[which].everywhere.store(down, Ordering::Release);
                    }
                }
            })
            .map_err(|error| error.to_string())?;
    }
    let mut bound = [0; 2];
    loop {
        let wanted = [0, 1].map(|which: usize| HELD[which].wanted.load(Ordering::Acquire));
        // Asking for one more shows the desktop's window again, so only for a
        // key that is new.
        if wanted.iter().zip(&bound).any(|(wanted, bound)| *wanted != 0 && wanted != bound) {
            let list: Vec<(&str, Options)> = NAMES
                .iter()
                .zip(&wanted)
                .filter_map(|((name, about), number)| {
                    let key = find(*number)?;
                    Some((*name, Options::from([("description", (*about).into()), ("preferred_trigger", key.shortcut.into())])))
                })
                .collect();
            bound = wanted;
            if !list.is_empty() {
                let result = answered(&|token| {
                    let options = Options::from([("handle_token", token.into())]);
                    portal.call("BindShortcuts", &(&session, &list, "", options))
                });
                if let Err(reason) = result {
                    log_line!("keys", "the desktop did not take the push-to-talk key: {reason}");
                }
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_key_is_named_once() {
        for (index, key) in KEYS.iter().enumerate() {
            for other in &KEYS[index + 1..] {
                assert!(key.number != other.number && key.code != other.code && key.page != other.page, "{}", key.page);
            }
        }
        assert_eq!(find(0xA4).unwrap().page, "AltLeft", "the key Relay starts with");
        assert_eq!(find(0x77).unwrap().page, "F8", "the whisper key");
    }
}
