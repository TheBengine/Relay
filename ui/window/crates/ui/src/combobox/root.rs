// SPDX-License-Identifier: AGPL-3.0-or-later
// After AriaCombobox of @base-ui/react/combobox, for what FormCombobox asks of it: one value, a given list, a field outside of the popup

use super::list_navigation::{use_list_navigation, ListNavigation};
use super::ComboboxOption;
use std::rc::Rc;
use ui_base::floating::Side;
use view::prelude::*;
use view::web::{Element, HtmlInputElement};

/// Why something changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Reason {
    None,
    InputPress,
    /// `typed`: by the keyboard, not filled in by the browser.
    InputChange { typed: bool },
    InputClear,
    ClearPress,
    TriggerPress,
    ItemPress,
    ListNavigation,
    EscapeKey,
    OutsidePress,
    FocusOut,
    ClosePress,
}
impl Reason {
    fn is_input(self) -> bool {
        matches!(self, Reason::InputChange { .. })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Transition {
    Starting,
    Ending,
}
impl Transition {
    pub fn attribute(this: Option<Self>, wanted: Self) -> Option<&'static str> {
        (this == Some(wanted)).then_some("")
    }
}

pub(super) type Options = Rc<Vec<ComboboxOption>>;

pub(super) struct RootOptions {
    pub id: Str,
    pub options: Options,
    /// Its place in `options`.
    pub selected: Option<usize>,
    pub open: bool,
    pub disabled: bool,
    /// `None`: everything is shown, whatever stands in the field.
    pub filter: Option<Callback<(ComboboxOption, Str), bool>>,
    pub open_on_input_click: bool,
    /// The field stands in the popup: it starts empty and only searches.
    pub is_input_inside: bool,
    pub on_value_change: Callback<(Option<usize>, Reason)>,
    /// Answers whether it may; the owner sets `open`.
    pub on_open_change: Callback<(bool, Reason), bool>,
    pub on_input_value_change: Callback<(Str, Reason)>,
}

/// What the parts share.
#[derive(Clone, PartialEq)]
pub(super) struct Root {
    pub id: Str,
    pub options: Options,
    pub selected: Option<usize>,
    /// Places in `options`.
    pub filtered: Rc<Vec<usize>>,
    pub open: bool,
    pub mounted: bool,
    pub transition: Option<Transition>,
    pub disabled: bool,
    pub open_on_input_click: bool,
    pub is_input_inside: bool,
    pub input_value: State<Str>,
    pub active: State<Option<usize>>,
    pub popup_side: State<Side>,
    pub group: State<Option<Element>>,
    pub input: State<Option<Element>>,
    pub trigger: State<Option<Element>>,
    pub clear: Ref<Option<Element>>,
    pub positioner: State<Option<Element>>,
    pub popup: Ref<Option<Element>>,
    pub list: State<Option<Element>>,
    pub list_id: Str,
    pub start_dismiss: Ref<Option<Element>>,
    pub end_dismiss: Ref<Option<Element>>,
    /// The button at the end counts as what the popup belongs to since it was pressed.
    pub trigger_is_reference: State<bool>,
    /// The kind of event that opened it.
    pub open_event: Ref<Option<String>>,
    pub pointer_down_item: Ref<Option<Element>>,
    pub navigation: ListNavigation,
    pub set_open: Callback<(bool, Reason)>,
    pub set_input_value: Callback<(Str, Reason)>,
    pub set_selected: Callback<(Option<usize>, Reason)>,
    /// Forgets both what is highlighted and where the selection stood.
    pub clear_indices: Callback,
    pub unmount: Callback,
}

impl Root {
    pub fn is_empty(&self) -> bool {
        self.filtered.is_empty()
    }
    pub fn field(&self) -> Option<HtmlInputElement> {
        untracked(|| self.input.get()).map(|input| input.unchecked_into())
    }
    pub fn focus_field(&self) {
        if let Some(input) = self.field() {
            let _ = input.focus();
        }
    }
    /// Only while there is a popup.
    pub fn shown_side(&self) -> Option<&'static str> {
        (self.mounted && self.positioner.with(Option::is_some)).then(|| super::popup::side_name(self.popup_side.get()))
    }
    /// `floatingRootContext.setOpen`: remembers what opened it as well.
    pub fn set_open_by(&self, open: bool, reason: Reason, event: &web::Event) {
        let kind = event.type_();
        if !open || !self.open || matches!(kind.as_str(), "click" | "mousedown") {
            self.open_event.set(open.then_some(kind));
        }
        self.set_open.call((open, reason));
    }
    pub fn handle_selection(&self, option: usize) {
        self.set_selected.call((Some(option), Reason::ItemPress));
        self.set_open.call((false, Reason::ItemPress));
    }
}

/// Clicks an item as if by hand.
pub(super) fn click_item(root: &Root, index: usize) {
    if let Some(item) = root.navigation.item(index) {
        item.unchecked_ref::<HtmlElement>().click();
    }
}

fn label_of(options: &Options, place: Option<usize>) -> Str {
    place.and_then(|place| options.get(place)).map(|option| option.label.clone()).unwrap_or_default()
}
fn trimmed(text: &Str) -> Str {
    ui_base::utils::js::trim(text).to_owned().into()
}

/// `collator.compare(a, b) === 0` of the browser's search: case, accents and punctuation do not count.
fn is_same_word(a: &str, b: &str) -> bool {
    thread_local! {
        static COLLATOR: js_sys::Function = {
            let options = js_sys::Object::new();
            for (name, value) in [("usage", "search".into()), ("sensitivity", "base".into()), ("ignorePunctuation", JsValue::TRUE)] {
                let _ = js_sys::Reflect::set(&options, &name.into(), &value);
            }
            js_sys::Intl::Collator::new(&js_sys::Array::new(), &options).compare()
        };
    }
    base::text::utf16_len(a) == base::text::utf16_len(b)
        && COLLATOR.with(|compare| compare.call2(&JsValue::UNDEFINED, &a.into(), &b.into())).is_ok_and(|order| order.as_f64() == Some(0.0))
}

/// `useValueChanged`
fn use_value_changed<T: PartialEq + Clone + 'static>(value: T, run: impl FnOnce() + 'static) {
    let known = use_ref(|| value.clone());
    use_layout_effect(value.clone(), move || {
        if known.replace(value.clone()) != value {
            run();
        }
    });
}

/// `data-starting-style` until the first frame, and mounted until `unmount`.
pub(super) fn use_transition(open: bool, was_open: bool) -> (State<bool>, Option<Transition>) {
    let kept = use_state(|| was_open);
    let settled = use_state(|| was_open);
    use_layout_effect(open, move || {
        if !open {
            settled.set(false);
            return None;
        }
        kept.set(true);
        (!untracked(|| settled.get())).then(|| Frame::next(move |_| settled.set(true)))
    });
    let transition = match (open, settled.get()) {
        (true, false) => Some(Transition::Starting),
        (false, _) if kept.get() => Some(Transition::Ending),
        _ => None,
    };
    (kept, transition)
}

/// Runs in the next frame, or when what moves on the element then has come to rest.
pub(super) fn when_still(element: Option<Element>, run: impl FnOnce() + 'static) -> Option<Frame> {
    let element = element?;
    Some(Frame::next(move |_| {
        let moving = js_sys::Reflect::get(&element, &"getAnimations".into())
            .ok()
            .and_then(|find| find.dyn_into::<js_sys::Function>().ok()?.call0(&element).ok());
        let moving = moving.map(|list| js_sys::Array::from(&list)).unwrap_or_default();
        let ends = moving.iter().filter_map(|one| js_sys::Reflect::get(&one, &"finished".into()).ok()).collect::<js_sys::Array>();
        view::spawn(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::all_settled(&ends)).await;
            view::flush_sync(run);
        });
    }))
}

pub(super) fn use_combobox_root(given: RootOptions) -> Root {
    let RootOptions { id, options, selected, open, disabled, filter, open_on_input_click, is_input_inside, .. } = given;
    let (on_value_change, on_open_change, on_input_value_change) =
        (given.on_value_change, given.on_open_change, given.on_input_value_change);
    let query_changed_after_open = use_state(|| false);
    let close_query = use_state(|| None::<Str>);
    /// What was typed, to highlight the first hit for it once there is a list.
    #[derive(Clone, Copy, PartialEq)]
    struct PendingHighlight {
        has_query: bool,
    }
    let pending_highlight = use_ref(|| None::<PendingHighlight>);
    let label_of = move |options: &Options, place| if is_input_inside { Str::default() } else { label_of(options, place) };
    let selected_label = label_of(&options, selected);
    let first_input_value = use_ref(|| selected_label.clone());
    let input_value = use_state(|| selected_label.clone());
    let active = use_state(|| None::<usize>);
    let selected_index = use_state(|| None::<usize>);
    let group = use_state(|| None::<Element>);
    let input = use_state(|| None::<Element>);
    let trigger = use_state(|| None::<Element>);
    let positioner = use_state(|| None::<Element>);
    let list = use_state(|| None::<Element>);
    let trigger_is_reference = use_state(|| false);

    let typed = input_value.get();
    let query = close_query.get().filter(|_| !open).unwrap_or_else(|| trimmed(&typed));
    let is_query_changed = query_changed_after_open.get();
    // The name of what is chosen does not search for itself.
    let shows_all = query.is_empty() || (!is_query_changed && is_same_word(&selected_label, &query));
    let filter_query = if shows_all { Str::default() } else { query.clone() };
    let filtered = use_memo((options.clone(), filter_query.clone(), filter.clone()), || {
        let fits = |option: &ComboboxOption| match &filter {
            Some(filter) if !filter_query.is_empty() => filter.call((option.clone(), filter_query.clone())),
            _ => true,
        };
        Rc::new(options.iter().enumerate().filter(|(_, option)| fits(option)).map(|(place, _)| place).collect::<Vec<_>>())
    });
    let input_matches_selected = typed == selected_label;

    let set_input_value = use_latest(with!((on_input_value_change) move |(next, reason): (Str, Reason)| {
        on_input_value_change.call((next.clone(), reason));
        if let Reason::InputChange { typed } = reason {
            if open && untracked(|| close_query.get()).is_some() {
                close_query.set(None);
            }
            if typed {
                let has_query = !trimmed(&next).is_empty();
                if has_query {
                    query_changed_after_open.set(true);
                }
                pending_highlight.set(Some(PendingHighlight { has_query }));
                scroll_to_top(untracked(|| list.get()));
                if has_query && open && untracked(|| active.get()).is_none() {
                    active.set(Some(0));
                }
            }
        }
        input_value.set(next);
    }));

    let reopen = with!((typed) move |by_input: bool| {
        // What was typed still filters, so it stays known as typed.
        if !by_input && (typed.is_empty() || input_matches_selected) {
            query_changed_after_open.set(false);
        }
        close_query.set(None);
    });
    let set_open = use_latest(with!((query, reopen) move |(next, reason): (bool, Reason)| {
        if open == next {
            return;
        }
        let allowed = on_open_change.call((next, reason));
        let is_pending = pending_highlight.with(|pending| pending.is_some_and(|pending| pending.has_query));
        if is_pending && reason.is_input() != allowed {
            pending_highlight.set(None);
        }
        if !allowed {
            return;
        }
        if next && untracked(|| close_query.get()).is_some() {
            reopen(reason.is_input());
        }
        if !next && is_query_changed {
            close_query.set(Some(query.clone()));
            if query.is_empty() {
                query_changed_after_open.set(false);
            }
        }
    }));
    let set_selected = use_latest(with!((options, set_input_value) move |(next, reason): (Option<usize>, Reason)| {
        on_value_change.call((next, reason));
        set_input_value.call((label_of(&options, next), reason));
    }));

    let popup = use_ref(|| None::<Element>);
    let (kept, transition) = use_transition(open, false);
    let mounted = open || kept.get();
    let unmount = use_latest(with!((selected_label, set_input_value) move |()| {
        if open {
            return;
        }
        kept.set(false);
        query_changed_after_open.set(false);
        close_query.set(None);
        active.set(None);
        let shown = untracked(|| input.get()).map(|input| input.unchecked_into::<HtmlInputElement>().value());
        if shown.is_some_and(|shown| *shown != *selected_label) {
            let reason = if selected_label.is_empty() { Reason::InputClear } else { Reason::None };
            set_input_value.call((selected_label.clone(), reason));
        }
    }));
    use_effect((mounted && !open, open), with!((unmount) move || {
        (mounted && !open).then(|| when_still(popup.get(), move || unmount.run())).flatten()
    }));

    let place_of_selected = with!((filtered) move || selected.and_then(|selected| filtered.iter().position(|place| *place == selected)));
    let pointer_down_item = use_ref(|| None::<Element>);
    let query_at_close = close_query.get();
    let known_close_query = use_ref(|| None::<Str>);
    let deps = (open, query_at_close.clone(), selected, filtered.clone());
    use_layout_effect(deps, with!((place_of_selected) move || {
        let released = known_close_query.replace(query_at_close.clone()).is_some() && query_at_close.is_none();
        if open && !released {
            return;
        }
        if !open {
            pointer_down_item.set(None);
        }
        selected_index.set(place_of_selected());
    }));
    use_layout_effect(open, move || {
        if !open && pending_highlight.with(|pending| pending.is_some_and(|pending| pending.has_query)) {
            pending_highlight.set(None);
        }
    });
    let now_active = active.get();
    let is_hidden = !(open || mounted && positioner.with(Option::is_some));
    let deps = (now_active, filtered.clone(), open, typed.clone());
    use_layout_effect(deps, with!((filtered, typed) move || {
        let is_blank = trimmed(&typed).is_empty();
        match pending_highlight.get() {
            Some(PendingHighlight { has_query: true }) => {
                if is_blank {
                    pending_highlight.set(None);
                } else if !is_hidden && !filtered.is_empty() {
                    active.set(Some(0));
                    pending_highlight.set(None);
                }
            }
            Some(PendingHighlight { has_query: false }) if is_blank => {
                pending_highlight.set(None);
                if !is_hidden && open {
                    // Back to what is chosen, once the whole list is there again.
                    view::queue_microtask(move || {
                        let is_blank = untracked(|| input_value.with(|value| trimmed(value).is_empty()));
                        if is_blank && selected.is_some() {
                            active.set(place_of_selected());
                        }
                    });
                }
            }
            _ => {}
        }
        if open && untracked(|| active.get()).is_some_and(|active| active >= filtered.len()) {
            active.set(None);
        }
    }));
    let has_none = filtered.is_empty();
    use_effect(has_none, move || {
        if has_none {
            active.set(None);
        }
    });

    use_value_changed(query.clone(), with!((query) move || {
        if open && !query.is_empty() && first_input_value.with(|first| *first != query) && !input_matches_selected {
            query_changed_after_open.set(true);
        }
    }));
    use_value_changed(open, move || {
        if open && untracked(|| close_query.get()).is_some() {
            reopen(false);
        }
    });
    let shows_selected = with!((set_input_value, selected_label) move || {
        if untracked(|| input_value.get()) != selected_label {
            set_input_value.call((selected_label.clone(), Reason::None));
        }
    });
    use_value_changed(selected.and_then(|selected| options.get(selected).cloned()), shows_selected.clone());
    use_value_changed((selected_label, options.clone()), move || {
        if !is_query_changed {
            shows_selected();
        }
    });

    use_layout_effect((open, input.get(), positioner.get()), move || trigger_is_reference.set(false));
    let open_event = use_ref(|| None::<String>);
    let navigation = use_list_navigation(super::list_navigation::NavigationOptions {
        enabled: !disabled,
        open,
        is_ending: transition == Some(Transition::Ending),
        count: filtered.len(),
        list,
        floating: positioner.get(),
        active,
        selected_index,
        focus_item_on_open: !is_query_changed,
    });
    let clear_indices = use_callback((), move |()| {
        active.set(None);
        selected_index.set(None);
    });
    Root {
        id,
        options,
        selected,
        filtered,
        open,
        mounted,
        transition,
        disabled,
        open_on_input_click,
        is_input_inside,
        input_value,
        active,
        popup_side: use_state(|| Side::Bottom),
        group,
        input,
        trigger,
        clear: use_ref(|| None),
        positioner,
        popup,
        list,
        list_id: use_id(),
        start_dismiss: use_ref(|| None),
        end_dismiss: use_ref(|| None),
        trigger_is_reference,
        open_event,
        pointer_down_item,
        navigation,
        set_open,
        set_input_value,
        set_selected,
        clear_indices,
        unmount,
    }
}

/// The nearest around the list that scrolls, inside of the popup.
fn scroll_to_top(list: Option<Element>) {
    let mut at = list;
    while let Some(element) = at {
        let style = dom::window().get_computed_style(&element).ok().flatten();
        let overflow = style.and_then(|style| style.get_property_value("overflow-y").ok()).unwrap_or_default();
        if matches!(overflow.as_str(), "auto" | "scroll") && element.scroll_height() > element.client_height() {
            element.set_scroll_top(0);
            return;
        }
        if element.has_attribute(super::popup::FOCUSABLE) {
            return;
        }
        at = element.parent_element();
    }
}
