// SPDX-License-Identifier: AGPL-3.0-or-later
// After Combobox of @base-ui/react with ComboboxInput in the popup: a button that opens a list with a search field

use super::form_combobox::ComboboxOption;
use super::input::visually_hidden;
use super::popup::{ComboboxItem, ComboboxList, ComboboxPortal, ComboboxPositioner, ItemState};
use super::root::{use_combobox_root, Reason, RootOptions};
use super::input::ComboboxInput;
use crate::utils::password_manager_autocomplete::password_manager_ignore_attributes;
use crate::{FocusRing, Tooltip};
use icons::CheckIcon;
use std::rc::Rc;
use ui_base::floating::{Align, Side};
use view::prelude::*;
use view::web::Element;

const TYPEAHEAD_RESET_MS: i32 = 750;
const SIDE_OFFSET: f64 = 8.0;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct SearchComboboxClasses {
    pub trigger: &'static str,
    pub positioner: &'static str,
    pub popup: &'static str,
    pub search_wrap: &'static str,
    pub search_input: &'static str,
    pub empty: &'static str,
    pub list: &'static str,
    pub item: &'static str,
    pub item_highlighted: &'static str,
    pub item_selected: &'static str,
    pub item_indicator: &'static str,
}

/// Opens above its button, or below when there is no room. `children` is what stands in the button.
#[component]
pub fn SearchCombobox(
    options: Rc<Vec<ComboboxOption>>,
    value: Option<Str>,
    on_change: Callback<Str>,
    /// An option and what was typed, trimmed.
    filter: Callback<(ComboboxOption, Str), bool>,
    render_option: Callback<ComboboxOption, Node>,
    /// Of the button; its tooltip too.
    trigger_label: Str,
    popup_label: Str,
    placeholder: Str,
    empty_message: Str,
    classes: SearchComboboxClasses,
    /// What `data-flx` of every part begins with.
    flx: &'static str,
    children: Node,
) -> Node {
    let generated_id = use_id();
    let id = use_memo(generated_id.clone(), || Str::from(format!("base-ui-{generated_id}")));
    let popup_id = Str::from(format!("{id}-popup"));
    let portal_id = use_id();
    let open_state = use_state(|| false);
    let open = open_state.get();
    let selected = options.iter().position(|option| option.value == value);
    let root = use_combobox_root(RootOptions {
        id: id.clone(),
        options: options.clone(),
        selected,
        open,
        disabled: false,
        filter: Some(filter),
        open_on_input_click: true,
        is_input_inside: true,
        on_input_value_change: Callback::new(|_: (Str, Reason)| {}),
        on_open_change: Callback::new(move |(next, _): (bool, Reason)| {
            open_state.set(next);
            true
        }),
        on_value_change: Callback::new(with!((options, on_change) move |(next, _): (Option<usize>, Reason)| {
            if let Some(value) = next.and_then(|next| options.get(next)).and_then(|option| option.value.clone()) {
                on_change.call(value);
            }
        })),
    });

    // The field has the focus while it is open; the button gets it back unless something else took it.
    let (trigger, input, positioner) = (root.trigger, root.input, root.positioner);
    let is_there = positioner.with(Option::is_some) && input.with(Option::is_some);
    let had_focus = use_ref(|| false);
    use_effect((open, is_there), move || {
        if open && is_there {
            had_focus.set(true);
            return Some(Frame::next(move |_| focus(untracked(|| input.get()))));
        }
        if !open && had_focus.replace(false) {
            // A press beside it moves the focus first.
            return Some(Frame::next(move |_| {
                let now = dom::document().active_element();
                let is_free = now.as_ref().is_none_or(|now| {
                    now == dom::body().unchecked_ref::<Element>() || untracked(|| positioner.get()).is_some_and(|popup| popup.contains(Some(now)))
                });
                if is_free {
                    focus(untracked(|| trigger.get()));
                }
            }));
        }
        None
    });

    let place = use_callback((), move |element: Option<Element>| trigger.set(element));
    let typed = use_ref(String::new);
    let reset = use_ref(|| None::<Timer>);
    let pressed = use_ref(|| false);
    let on_mouse_down = with!((root) move |event: MouseEvent| {
        if event.button() == 0 {
            pressed.set(true);
            root.set_open_by(!open, Reason::TriggerPress, &event);
        }
    });
    // Only what no pointer has pressed: Enter, the space bar, screen readers.
    let on_click = with!((root) move |event: MouseEvent| {
        if !pressed.replace(false) {
            root.set_open_by(!open, Reason::TriggerPress, &event);
        }
    });
    let on_key_down = with!((root, options) move |event: KeyboardEvent| {
        pressed.set(false);
        let key = event.key();
        if matches!(key.as_str(), "ArrowDown" | "ArrowUp") {
            event.prevent_default();
            event.stop_propagation();
            root.set_open.call((true, Reason::ListNavigation));
            return;
        }
        // Letters on the closed button choose at once.
        let is_letter = key.chars().count() == 1 && !(event.ctrl_key() || event.meta_key() || event.alt_key());
        if open || !is_letter || key == " " && typed.with(String::is_empty) {
            return;
        }
        if key == " " {
            event.prevent_default();
        }
        let key = key.to_lowercase();
        // The same letter again goes on to the next that begins with it.
        let search = typed.with(|typed| if *typed == key { key.clone() } else { format!("{typed}{key}") });
        let from = selected.map_or(0, |selected| if search.chars().count() == 1 { selected + 1 } else { selected });
        let count = options.len();
        let found = (0..count).map(|step| (from + step) % count)
            .find(|at| options.get(*at).is_some_and(|option| option.label.to_lowercase().starts_with(&search)));
        typed.set(search);
        reset.set(Some(Timer::after(TYPEAHEAD_RESET_MS, move || typed.set(String::new()))));
        if let Some(found) = found.filter(|found| Some(*found) != selected) {
            root.set_selected.call((Some(found), Reason::None));
        }
    });

    let part = |name: &str| Str::from(format!("{flx}.{name}"));
    let flag = |on: bool| on.then_some("");
    let item_class = use_callback((), move |state: ItemState| cx![
        classes.item,
        (state.highlighted, classes.item_highlighted),
        (state.selected, classes.item_selected),
    ]);
    let items = root.filtered.iter().enumerate().filter_map(|(index, place)| {
        let option = options.get(*place)?;
        Some(jsx! {
            <ComboboxItem key={option.value_text().to_owned()} root={&root} index={index} place={*place} isDisabled={option.is_disabled}
                className={&item_class} data-flx={part("item")}>
                {render_option.call(option.clone())}
                {(selected == Some(*place)).then(|| jsx! {
                    <span data-selected="" aria-hidden="true" className={classes.item_indicator} data-flx={part("item-indicator")}>
                        <CheckIcon weight="bold" data-flx={part("item-check-icon")} />
                    </span>
                })}
            </ComboboxItem>
        })
    });
    let items = if root.mounted { items.collect::<Vec<_>>() } else { Vec::new() };
    let popup = Attrs::new().set("role", "dialog").set("id", popup_id.clone()).set("aria-label", popup_label.clone()).set("data-flx", part("popup"));
    let guard = || jsx! {
        <span data-type="outside" tabIndex={0} aria-hidden="true" {..Attrs::new().set("data-base-ui-focus-guard", "")} style={visually_hidden(true)} />
    };
    let selected_value = value.clone().unwrap_or_default();
    jsx! {
        <>
            <Tooltip text={trigger_label.clone()} data-flx={part("tooltip")}>
                <FocusRing offset={-2.0} data-flx={part("focus-ring")}>
                    <button type="button" tabIndex={0} id={&id} role="combobox"
                        aria-expanded={if open { "true" } else { "false" }} aria-haspopup="dialog"
                        aria-controls={open.then(|| popup_id.clone())} aria-label={trigger_label}
                        data-popup-open={flag(open)} data-pressed={flag(open)} data-popup-side={root.shown_side()}
                        data-list-empty={flag(root.is_empty())} data-placeholder={flag(selected.is_none())}
                        className={classes.trigger} ref={place}
                        onMouseDown={on_mouse_down} onClick={on_click} onKeyDown={on_key_down} data-flx={part("trigger")}
                    >
                        {children}
                    </button>
                </FocusRing>
            </Tooltip>
            {(open && is_there).then(guard)}
            {(open && is_there).then(|| jsx! {
                <span aria-owns={&portal_id} style={style! { "clip-path" => "inset(50%)", "position" => "fixed", "top" => "0", "left" => "0" }} />
            })}
            <ComboboxPortal root={&root} id={&portal_id} data-flx={part("portal")}>
                <ComboboxPositioner root={&root} sideOffset={SIDE_OFFSET} align={Align::End} preferredSide={Side::Top}
                    popupClass={classes.popup} popup={popup} className={classes.positioner} data-flx={part("positioner")}>
                    <div className={classes.search_wrap} data-flx={part("search-wrap")}>
                        <ComboboxInput root={&root} className={classes.search_input} placeholder={placeholder} aria-label={popup_label}
                            {..password_manager_ignore_attributes()} data-flx={part("search-input")} />
                    </div>
                    <div role="status" aria-live="polite" aria-atomic="true" className={classes.empty} data-flx={part("empty")}>
                        {root.is_empty().then_some(empty_message)}
                    </div>
                    <ComboboxList root={&root} className={classes.list} data-flx={part("list")}>{items}</ComboboxList>
                </ComboboxPositioner>
            </ComboboxPortal>
            {(open && is_there).then(guard)}
            <input id={format!("{id}-hidden-input")} tabIndex={-1} aria-hidden="true" value={selected_value} style={visually_hidden(true)}
                onFocus={move || focus(untracked(|| trigger.get()))} />
        </>
    }
}

fn focus(element: Option<Element>) {
    if let Some(element) = element {
        let how = web::FocusOptions::new();
        how.set_prevent_scroll(true);
        let _ = element.unchecked_ref::<HtmlElement>().focus_with_options(&how);
    }
}
