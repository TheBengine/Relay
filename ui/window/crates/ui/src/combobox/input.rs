// SPDX-License-Identifier: AGPL-3.0-or-later
// After ComboboxInput, ComboboxInputGroup, ComboboxTrigger, ComboboxClear and ComboboxInternalDismissButton of @base-ui/react

use super::root::{click_item, use_transition, when_still, Reason, Root, Transition};
use ui_base::utils::later;
use view::prelude::*;
use view::web::{Element, HtmlInputElement};

const INTERACTIVE: &str = "button,a[href],[role=\"button\"],select,[tabindex]:not([tabindex=\"-1\"]),    input:not([type='hidden']):not([disabled]),[contenteditable]:not([contenteditable='false']),textarea:not([disabled])";

fn flag(on: bool) -> Option<&'static str> {
    on.then_some("")
}

/// The `data-*` that the group, the field and the button at its end have in common.
fn state_attributes(root: &Root) -> Attrs {
    Attrs::new()
        .set("data-popup-open", flag(root.open))
        .set("data-pressed", flag(root.open))
        .set("data-disabled", flag(root.disabled))
        .set("data-popup-side", root.shown_side())
        .set("data-list-empty", flag(root.is_empty()))
}
fn aria_controls(root: &Root) -> Option<Str> {
    (root.open && root.list.with(Option::is_some)).then(|| root.list_id.clone())
}

/// The id of what is highlighted.
pub(super) fn active_item(root: &Root) -> Option<String> {
    root.active.get().filter(|_| root.open && !root.disabled).map(|active| format!("{}-{active}", root.id))
}

pub(super) fn visually_hidden(is_input: bool) -> Style {
    style! {
        "clip-path" => "inset(50%)", "overflow" => "hidden", "white-space" => "nowrap", "border" => "0", "padding" => "0",
        "width" => "1px", "height" => "1px", "margin" => if is_input { "0" } else { "-1px" },
        "position" => if is_input { "fixed" } else { "absolute" },
        "top" => is_input.then_some("0"), "left" => is_input.then_some("0"),
    }
}

/// Pressing beside the field, but within the group, is as pressing the field.
pub(super) fn group_attributes(root: &Root) -> Attrs {
    let root = root.clone();
    let group = root.group;
    let place = use_callback((), move |element: Option<Element>| group.set(element));
    let press = with!((root) move |event: MouseEvent| {
        let target = event.target_element().filter(|target| *target != event.current_target());
        if target.is_some_and(|target| target.closest(INTERACTIVE).ok().flatten().is_some()) {
            return;
        }
        event.prevent_default();
        if root.disabled {
            return;
        }
        root.focus_field();
        if root.open_on_input_click {
            root.set_open.call((true, Reason::InputPress));
        }
    });
    state_attributes(&root)
        .set("data-placeholder", flag(root.selected.is_none()))
        .set("role", "group")
        .refer(place)
        .on("mousedown", press)
}

/// The field. What the owner wants to hear of it comes in `rest` and is told first.
#[component]
pub(super) fn ComboboxInput(root: Root, class_name: Str, #[rest] rest: Attrs) -> Node {
    let composing = use_state(|| None::<Str>);
    let input = root.input;
    let place = use_callback((), move |element: Option<Element>| input.set(element));
    let is_disabled = root.disabled;
    let own_id = use_id();
    let field_id = if root.is_input_inside { own_id } else { root.id.clone() };
    let on_change = with!((root) move |event: InputEvent| {
        let value = Str::from(event.value());
        let kind = event.input_type();
        let typed = untracked(|| composing.with(Option::is_some)) || !(kind.is_empty() || kind == "insertReplacementText");
        let opens = typed && !is_disabled && !ui_base::utils::js::trim(&value).is_empty();
        if untracked(|| composing.with(Option::is_some)) {
            composing.set(Some(value));
        } else {
            root.set_input_value.call((value.clone(), Reason::InputChange { typed }));
            if value.is_empty() && !root.is_input_inside {
                root.set_selected.call((None, Reason::InputClear));
                if !root.open_on_input_click {
                    root.set_open.call((false, Reason::InputClear));
                }
            }
        }
        if opens {
            root.set_open.call((true, Reason::InputChange { typed }));
        }
    });
    let on_composed = with!((root) move |event: CompositionEvent| {
        composing.set(None);
        root.set_input_value.call((event.value().into(), Reason::InputChange { typed: true }));
    });
    let on_key_down = with!((root) move |event: KeyboardEvent| {
        if !(event.ctrl_key() || event.shift_key() || event.alt_key() || event.meta_key()) && !is_disabled {
            own_key(&root, &event);
        }
        // Then what useDismiss and useListNavigation do with it.
        if event.key() == "Escape" && root.open && !is_disabled {
            close_by_escape(&root, &event);
        }
        if root.navigation.key_down.call(event.clone()) {
            root.set_open_by(true, Reason::ListNavigation, event.native());
        }
    });
    let on_mouse_down = with!((root) move |event: MouseEvent| {
        if event.button() == 0 && !is_disabled && root.open_on_input_click {
            root.set_open_by(true, Reason::InputPress, &event);
        }
    });
    jsx! {
        <>
            {(root.open && !root.is_input_inside).then(|| jsx!(<DismissButton root={&root} target={root.start_dismiss} />))}
            <input
                {..state_attributes(&root)}
                autocomplete="off" spellcheck="false" autocorrect="off" autocapitalize="none"
                role="combobox" aria-expanded={if root.open { "true" } else { "false" }} aria-haspopup="listbox"
                aria-controls={aria_controls(&root)} aria-autocomplete="list"
                aria-activedescendant={active_item(&root)}
                ref={place} id={field_id} className={class_name} disabled={is_disabled}
                value={composing.get().unwrap_or_else(|| root.input_value.get())}
                onChange={on_change} onKeyDown={on_key_down} onMouseDown={on_mouse_down}
                onCompositionStart={move |event: CompositionEvent| composing.set(Some(event.value().into()))}
                onCompositionEnd={on_composed}
                {..rest}
            />
        </>
    }
}

fn own_key(root: &Root, event: &KeyboardEvent) {
    let input: HtmlInputElement = event.current();
    let handled = || {
        event.prevent_default();
        event.stop_propagation();
    };
    match event.key().as_str() {
        "Home" => {
            handled();
            let _ = input.set_selection_range(0, 0);
            input.set_scroll_left(0);
        }
        "End" => {
            handled();
            let end = base::text::utf16_len(&input.value()) as u32;
            let _ = input.set_selection_range(end, end);
            input.set_scroll_left(input.scroll_width() - input.client_width());
        }
        "Escape" if !root.mounted => {
            root.set_input_value.call((Str::default(), Reason::EscapeKey));
            root.set_selected.call((None, Reason::EscapeKey));
            if root.selected.is_some() {
                event.stop_propagation();
            }
        }
        "Enter" if root.open && event.which() != 229 => match untracked(|| root.active.get()) {
            None => root.set_open.call((false, Reason::None)),
            Some(active) => {
                handled();
                click_item(root, active);
            }
        },
        _ => {}
    }
}

pub(super) fn close_by_escape(root: &Root, event: &KeyboardEvent) {
    if event.is_composing() {
        return;
    }
    root.set_open_by(false, Reason::EscapeKey, event);
    event.prevent_default();
    event.stop_propagation();
}

/// The button at the end of the field.
#[component]
pub(super) fn ComboboxTrigger(root: Root, children: Node, #[rest] rest: Attrs) -> Node {
    let trigger = root.trigger;
    let place = use_callback((), move |element: Option<Element>| trigger.set(element));
    let pointer = use_ref(|| None::<String>);
    let frame = use_ref(|| None::<Frame>);
    let is_disabled = root.disabled;
    // A second press closes only what a press has opened.
    let toggle = with!((root) move |event: &web::Event, also_by_key: bool| {
        let closes = root.open && root.open_event.with(|opened| match opened.as_deref() {
            None | Some("click" | "mousedown") => true,
            Some("keydown" | "keyup") => also_by_key,
            Some(_) => false,
        });
        root.set_open_by(!closes, Reason::TriggerPress, event);
    });
    let toggle = use_latest(move |(event, also_by_key): (web::Event, bool)| toggle(&event, also_by_key));
    let on_mouse_down = with!((root, toggle) move |event: MouseEvent| {
        if is_disabled {
            return;
        }
        root.trigger_is_reference.set(true);
        if pointer.with(|kind| kind.as_deref() != Some("touch")) {
            root.focus_field();
            event.prevent_default();
        }
        if event.button() == 0 {
            let event: web::Event = event.native().clone().into();
            later(frame.replace(Some(Frame::next(with!((toggle) move |_| toggle.call((event, false)))))));
        }
    });
    let on_key_down = with!((root) move |event: KeyboardEvent| {
        pointer.set(None);
        if matches!(event.key().as_str(), "ArrowDown" | "ArrowUp") {
            event.prevent_default();
            event.stop_propagation();
            root.set_open.call((true, Reason::ListNavigation));
            root.focus_field();
        }
    });
    jsx! {
        <button {..state_attributes(&root)} {..rest} type="button" ref={place} tabIndex={-1} disabled={is_disabled}
            data-placeholder={flag(root.selected.is_none())}
            aria-expanded={if root.open { "true" } else { "false" }} aria-haspopup="listbox" aria-controls={aria_controls(&root)}
            onPointerDown={move |event: PointerEvent| pointer.set(Some(event.pointer_type()))}
            onMouseDown={on_mouse_down} onKeyDown={on_key_down}
            onClick={move |event: MouseEvent| {
                if pointer.take().is_none() {
                    toggle.call((event.native().clone().into(), true));
                }
            }}
        >
            {children}
        </button>
    }
}

/// Takes the choice back. There only while something is chosen.
#[component]
pub(super) fn ComboboxClear(root: Root, children: Node, #[rest] rest: Attrs) -> Node {
    let visible = root.selected.is_some();
    let (kept, transition) = use_transition(visible, visible);
    let clear = root.clear;
    use_effect(visible, move || (!visible).then(|| when_still(clear.get(), move || kept.set(false))).flatten());
    if !visible && !kept.get() {
        return Node::Empty;
    }
    let is_disabled = root.disabled;
    jsx! {
        <button {..rest} type="button" ref={clear} tabIndex={-1} disabled={is_disabled}
            data-disabled={flag(is_disabled)} data-visible={flag(visible)} data-popup-open={flag(root.open)}
            data-starting-style={Transition::attribute(transition, Transition::Starting)}
            data-ending-style={Transition::attribute(transition, Transition::Ending)}
            onMouseDown={|event: MouseEvent| event.prevent_default()}
            onClick={with!((root) move || {
                root.set_input_value.call((Str::default(), Reason::ClearPress));
                root.set_selected.call((None, Reason::ClearPress));
                root.clear_indices.run();
                root.focus_field();
            })}
        >
            {children}
        </button>
    }
}

/// Closes the popup, for screen readers only.
#[component]
pub(super) fn DismissButton(root: Root, target: Ref<Option<Element>>) -> Node {
    let close = with!((root) move || root.set_open.call((false, Reason::ClosePress)));
    jsx!(<span ref={target} role="button" aria-label="Dismiss" style={visually_hidden(false)} onClick={close} />)
}
