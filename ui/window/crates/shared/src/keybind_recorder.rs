// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/components/{KeybindRecorder.tsx,KeybindRecorderCapture.ts}

//! Left out: keys caught while another program is in front, which only Electron offers the source.

use base::{texts, tr};
use css::KeybindRecorder as styles;
use icons::{ArrowCounterClockwiseIcon, KeyboardIcon, PencilSimpleIcon, TrashIcon, Weight};
use state::input::input_keybind::platform;
use state::input::keybind_utils::format_key_combo;
use state::input::keyboard_utils::{combos_loose_equal, is_keybind_modifier_key, is_keyboard_activation_key};
use state::keybindings::gamepad::pressed_gamepad_buttons;
use state::keybindings::keybind_manager::keybind_manager;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui::keybind_hint::KeyCombo;
use ui::{Button, ButtonVariant, FocusRing, Trans};
use ui_base::focus_ring::Offset;
use ui_base::popover::{Popout, PopoutRender};
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn is_set(combo: &KeyCombo) -> bool {
    !combo.key.is_empty()
        || combo.code.as_ref().is_some_and(|code| !code.is_empty())
        || combo.mouse_button.is_some()
        || combo.gamepad_button.is_some()
}

/// Control, Alt, Shift and Meta, in this order.
type Held = [bool; 4];

fn with_modifiers([ctrl, alt, shift, meta]: Held, apple: bool, combo: KeyCombo) -> KeyCombo {
    KeyCombo { ctrl_or_meta: if apple { meta } else { ctrl }, ctrl: apple && ctrl, alt, shift, meta: !apple && meta, ..combo }
}

/// What the keys pressed so far mean. A key ends it, or letting go of modifiers alone.
#[derive(Default)]
struct Recording {
    apple: bool,
    held: Vec<String>,
    seen: Vec<String>,
    last_modifier: Option<KeyCombo>,
}
enum Heard {
    Nothing,
    Preview(KeyCombo),
    Done(KeyCombo),
}

impl Recording {
    fn down(&mut self, key: &str, code: &str, held: Held) -> Heard {
        let key = match key {
            "Spacebar" => " ",
            "Break" => "Pause",
            key => key,
        };
        let named = KeyCombo { key: key.to_owned().into(), code: Some(code.to_owned().into()), ..KeyCombo::default() };
        if is_keybind_modifier_key(key) {
            for list in [&mut self.held, &mut self.seen] {
                if !list.iter().any(|known| known == code) {
                    list.push(code.to_owned());
                }
            }
            let combo = with_modifiers(held, self.apple, named);
            self.last_modifier = Some(KeyCombo { modifier_only: true, ..combo.clone() });
            return Heard::Preview(combo);
        }
        let is_held = |name: &str| self.held.iter().any(|code| code.strip_prefix(name).is_some_and(|side| matches!(side, "Left" | "Right")));
        let [ctrl, alt, shift, meta] = held;
        let all = [ctrl || is_held("Control"), alt || is_held("Alt"), shift || is_held("Shift"), meta || is_held("Meta")];
        let combo = with_modifiers(all, self.apple, named);
        if key.is_empty() && code.is_empty() { Heard::Preview(combo) } else { Heard::Done(combo) }
    }

    fn up(&mut self, key: &str, code: &str) -> Heard {
        if !is_keybind_modifier_key(key) {
            return Heard::Nothing;
        }
        self.held.retain(|known| known != code);
        let Some(combo) = self.last_modifier.clone().filter(|_| self.held.is_empty()) else { return Heard::Nothing };
        let flags = [combo.shift, combo.ctrl, combo.alt, combo.meta, combo.ctrl_or_meta].into_iter().filter(|flag| *flag).count();
        let seen = |code: &str| self.seen.iter().any(|known| known == code);
        let both = ["Shift", "Control", "Alt", "Meta"].into_iter().find(|name| seen(&format!("{name}Left")) && seen(&format!("{name}Right")));
        match both.filter(|_| flags == 1) {
            Some(name) => Heard::Done(KeyCombo { code: Some(format!("{name}Left").into()), both_sides: true, ..combo }),
            None => Heard::Done(combo),
        }
    }
}

/// Listens to everything until a shortcut is there (`Some`) or Escape was pressed (`None`).
fn record(preview: impl Fn(KeyCombo) + 'static, done: impl Fn(Option<KeyCombo>) + 'static) -> Cleanup {
    let apple = platform().apple;
    let recording = Rc::new(RefCell::new(Recording { apple, ..Default::default() }));
    let is_over = Rc::new(Cell::new(false));
    let done = Rc::new(move |combo: Option<KeyCombo>| {
        if !is_over.replace(true) {
            done(combo);
        }
    });
    let heard = Rc::new(with!((done) move |heard: Heard| match heard {
        Heard::Nothing => {}
        Heard::Preview(combo) => preview(combo),
        Heard::Done(combo) => done(Some(combo)),
    }));
    let window = dom::window();
    let capture = Listen { capture: true, ..Listen::default() };
    let stop = |event: &web::Event| {
        event.prevent_default();
        event.stop_propagation();
    };
    let key_down = with!((recording, heard, done) move |event: web::KeyboardEvent| {
        stop(&event);
        if event.key() == "Escape" {
            return done(None);
        }
        let held = [event.ctrl_key(), event.alt_key(), event.shift_key(), event.meta_key()];
        let result = recording.borrow_mut().down(&event.key(), &event.code(), held);
        heard(result);
    });
    let key_up = move |event: web::KeyboardEvent| {
        let result = recording.borrow_mut().up(&event.key(), &event.code());
        heard(result);
    };
    let mouse_down = with!((done) move |event: web::MouseEvent| {
        if (0..=4).contains(&event.button()) {
            stop(&event);
            let held = [event.ctrl_key(), event.alt_key(), event.shift_key(), event.meta_key()];
            let button = KeyCombo { mouse_button: Some(event.button().into()), ..KeyCombo::default() };
            done(Some(with_modifiers(held, apple, button)));
        }
    });
    let listeners = [
        Listener::with(&window, "keydown", capture, key_down),
        Listener::with(&window, "keyup", capture, key_up),
        Listener::with(&window, "mousedown", capture, mouse_down),
        Listener::with(&window, "contextmenu", capture, move |event: web::MouseEvent| stop(&event)),
    ];
    let frame: Rc<RefCell<Option<Frame>>> = Rc::default();
    poll_gamepads(Rc::downgrade(&frame), pressed_gamepad_buttons(), done);
    Cleanup::new(move || drop((listeners, frame)))
}

/// Buttons that were down from the beginning only count once they were let go.
fn poll_gamepads(frame: std::rc::Weak<RefCell<Option<Frame>>>, already: Vec<(u32, u32)>, done: Rc<dyn Fn(Option<KeyCombo>)>) {
    let Some(slot) = frame.upgrade() else { return };
    let next = Frame::next(move |_| {
        let pressed = pressed_gamepad_buttons();
        if let Some((_, button)) = pressed.iter().find(|button| !already.contains(button)) {
            return done(Some(KeyCombo { gamepad_button: Some(*button), ..KeyCombo::default() }));
        }
        poll_gamepads(frame, pressed, done);
    });
    slot.replace(Some(next));
}

#[component]
fn KeybindEditorPopout(
    value: KeyCombo,
    default_value: Option<KeyCombo>,
    on_save: Callback<KeyCombo>,
    on_clear: Option<Callback>,
    on_reset: Option<Callback>,
    on_close: Callback,
) -> Node {
    let mac = platform().mac;
    let is_recording = use_state(|| true);
    let preview = use_state(|| None::<KeyCombo>);
    let current = preview.get().unwrap_or_else(|| value.clone());
    let has_value = is_set(&current);
    let is_modified = default_value.as_ref().is_some_and(|default| !combos_loose_equal(Some(&current), Some(default)));
    use_effect((), || {
        keybind_manager().suspend();
        Cleanup::new(|| keybind_manager().resume())
    });
    let global = value.global;
    let save = use_latest(move |combo: KeyCombo| on_save.call(combo));
    use_effect(is_recording.get(), move || {
        is_recording.get().then(|| {
            record(move |combo| preview.set(Some(combo)), move |combo| {
                is_recording.set(false);
                let combo = combo.map(|combo| KeyCombo { global, enabled: Some(true), ..combo });
                preview.set(combo.clone());
                if let Some(combo) = combo {
                    save.call(combo);
                }
            })
        })
    });
    let start = move || {
        preview.set(None);
        is_recording.set(true);
    };
    let flx = |part: &str| format!("input.keybind-recorder.keybind-editor-popout.{part}");
    let shown = if is_recording.get() {
        jsx! { <Trans>"Press a keybind…"</Trans> }
    } else if has_value {
        format_key_combo(&current, mac).into_node()
    } else {
        jsx! { <Trans>"Click to record"</Trans> }
    };
    let act = move |act: Callback| move || {
        preview.set(None);
        act.run();
    };
    jsx! {
        <div className={styles::popout} data-flx={flx("popout")}>
            <div className={styles::popoutHeader} data-flx={flx("popout-header")}>
                <span className={styles::popoutTitle} data-flx={flx("popout-title")}><Trans>"Edit keybind"</Trans></span>
                <span className={styles::popoutHint} data-flx={flx("popout-hint")}>
                    <Trans>"Press a key, mouse button, or gamepad button to bind. Escape cancels."</Trans>
                </span>
            </div>
            <FocusRing offset={Offset::all(-2.0)}>
                <div className={cx![styles::recorderBox, (is_recording.get(), styles::recorderBoxRecording)]} onClick={start}
                    onKeyDown={move |event: KeyboardEvent| {
                        if is_keyboard_activation_key(&event.key()) {
                            event.prevent_default();
                            start();
                        }
                    }}
                    tabIndex={0} role="button" aria-label={tr!("Record keybind")} data-flx={flx("recorder-box.start-recording")}>
                    <KeyboardIcon size={rem_from_px(20.0)} weight={Weight::Bold} className={styles::recorderIcon} data-flx={flx("recorder-icon")} />
                    <span className={styles::recorderText} data-flx={flx("recorder-text")}>{shown}</span>
                </div>
            </FocusRing>
            {default_value.map(|default| format_key_combo(&default, mac)).filter(|text| !text.is_empty()).map(|text| jsx! {
                <div className={styles::defaultRow} data-flx={flx("default-row")}>
                    <span className={styles::defaultLabel} data-flx={flx("default-label")}><Trans>"Default:"</Trans></span>
                    <span className={styles::defaultValue} data-flx={flx("default-value")}>{text}</span>
                </div>
            })}
            <div className={styles::popoutActions} data-flx={flx("popout-actions")}>
                <div className={styles::popoutActionsLeft} data-flx={flx("popout-actions-left")}>
                    {on_clear.filter(|_| has_value).map(|clear| jsx! {
                        <Button variant={ButtonVariant::Secondary} small onClick={act(clear)} data-flx={flx("button.clear")}
                            leftIcon={jsx! { <TrashIcon size={rem_from_px(16.0)} data-flx="input.keybind-recorder.keybind-editor-popout.trash-icon" /> }}>
                            <Trans>"Clear"</Trans>
                        </Button>
                    })}
                    {on_reset.filter(|_| is_modified).map(|reset| jsx! {
                        <Button variant={ButtonVariant::Secondary} small onClick={act(reset)} data-flx={flx("button.reset")}
                            leftIcon={jsx! { <ArrowCounterClockwiseIcon size={rem_from_px(16.0)} data-flx="input.keybind-recorder.keybind-editor-popout.arrow-counter-clockwise-icon" /> }}>
                            <Trans>"Reset"</Trans>
                        </Button>
                    })}
                </div>
                <Button variant={ButtonVariant::Secondary} small onClick={on_close} data-flx={flx("button.close")}><Trans>{texts::DONE}</Trans></Button>
            </div>
        </div>
    }
}

/// A shortcut, and by a click the small window that records another.
#[component]
pub fn KeybindRecorder(
    label: Node,
    /// The label beside instead of above.
    inline_label: bool,
    value: KeyCombo,
    default_value: Option<KeyCombo>,
    disabled: bool,
    on_change: Callback<KeyCombo>,
    on_clear: Option<Callback>,
    on_reset: Option<Callback>,
    class_name: Option<Str>,
    #[default("input.keybind-recorder.field")] data_flx: Str,
) -> Node {
    let trigger = use_ref(|| None::<HtmlElement>);
    let has_value = is_set(&value);
    let shown = if has_value { format_key_combo(&value, platform().mac).into() } else { tr!("No keybind set") };
    let editor = move |PopoutRender { on_close, .. }: PopoutRender| jsx! {
        <KeybindEditorPopout value={value.clone()} defaultValue={default_value.clone()} onSave={on_change.clone()} onClear={on_clear.clone()}
            onReset={on_reset.clone()} onClose={on_close} />
    };
    jsx! {
        <div className={cx![styles::field, (inline_label, styles::fieldInline)]} data-flx={data_flx}>
            <span className={styles::fieldLabel} data-flx="input.keybind-recorder.field-label">{label}</span>
            <Popout offsetMainAxis={8.0} offsetCrossAxis={0.0} returnFocusRef={ElementRef::from(trigger)} render={editor}
                data-flx="input.keybind-recorder.popout">
                <button ref={trigger} type="button"
                    className={cx![styles::recorder, (has_value, styles::hasValue), (disabled, styles::disabled), class_name]} disabled={disabled}
                    aria-label={tr!("Edit keybind")} data-flx="input.keybind-recorder.recorder.button">
                    <div className={styles::layout} data-flx="input.keybind-recorder.layout">
                        <div className={styles::editIconLeft} aria-hidden="true" data-flx="input.keybind-recorder.edit-icon-left">
                            <PencilSimpleIcon size={rem_from_px(12.0)} weight={Weight::Bold} data-flx="input.keybind-recorder.pencil-simple-icon" />
                        </div>
                        <div className={styles::inputWrapper} data-flx="input.keybind-recorder.input-wrapper">
                            <span className={styles::input} data-flx="input.keybind-recorder.input">{shown}</span>
                        </div>
                    </div>
                </button>
            </Popout>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = [false; 4];
    const CTRL: Held = [true, false, false, false];
    const SHIFT: Held = [false, false, true, false];

    #[test]
    fn a_key_ends_it_with_what_is_held() {
        let mut recording = Recording::default();
        assert!(matches!(recording.down("Control", "ControlLeft", CTRL), Heard::Preview(_)));
        let Heard::Done(combo) = recording.down("k", "KeyK", NONE) else { panic!() };
        assert!(combo.ctrl_or_meta && !combo.ctrl && !combo.modifier_only);
        assert_eq!((&*combo.key, combo.code.as_deref()), ("k", Some("KeyK")));
        let mut apple = Recording { apple: true, ..Default::default() };
        let Heard::Done(combo) = apple.down("k", "KeyK", CTRL) else { panic!() };
        assert!(combo.ctrl && !combo.ctrl_or_meta);
    }

    #[test]
    fn modifiers_alone_count_when_the_last_is_let_go() {
        let mut recording = Recording::default();
        recording.down("Shift", "ShiftLeft", SHIFT);
        assert!(matches!(recording.up("a", "KeyA"), Heard::Nothing));
        let Heard::Done(combo) = recording.up("Shift", "ShiftLeft") else { panic!() };
        assert!(combo.modifier_only && combo.shift && !combo.both_sides);
        let mut both = Recording::default();
        both.down("Shift", "ShiftRight", SHIFT);
        both.down("Shift", "ShiftLeft", SHIFT);
        assert!(matches!(both.up("Shift", "ShiftLeft"), Heard::Nothing));
        let Heard::Done(combo) = both.up("Shift", "ShiftRight") else { panic!() };
        assert!(combo.both_sides);
        assert_eq!(combo.code.as_deref(), Some("ShiftLeft"));
    }
}
