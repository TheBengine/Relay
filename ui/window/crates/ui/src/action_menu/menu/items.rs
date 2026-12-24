// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/menu/{item,checkbox-item,radio-group,radio-item,group,group-label,separator}

use ui_base::accessibility::focus_without_scrolling;
use super::focus;
use super::state::{use_menu_id, MenuRef, MENU};
use view::prelude::*;
use view::Handler;

/// What every line of a list does, submenu triggers too.
#[derive(Clone)]
pub(super) struct Line {
    pub list: MenuRef,
    pub node: Ref<Option<HtmlElement>>,
    pub highlighted: bool,
    /// A press with the right button that was held since the menu opened picks the item (macOS).
    pub picks_on_release: bool,
}

pub(super) fn use_line(list: &MenuRef, label: Str, picks_on_release: bool) -> Line {
    let list = list.clone();
    let node = use_ref(|| None::<HtmlElement>);
    use_layout_effect((list.clone(), label.clone()), with!((list) move || {
        let element = node.get();
        if let Some(element) = &element {
            list.add_item(element, label);
        }
        move || {
            if let Some(element) = element {
                list.remove_item(&element);
            }
        }
    }));
    let highlighted = use_computed(list.clone(), with!((list) move || list.is_highlighted(node.get().as_ref())));
    Line { list, node, highlighted, picks_on_release }
}

fn then<E: view::EventArg>(first: Option<Handler>, run: impl Fn(E) + 'static) -> Option<Handler> {
    use view::IntoHandler;
    Handler::both(first, run.into_handler())
}

/// The caller's handler stays silent while the item is disabled.
fn unless(disabled: bool, prevent: bool, handler: Option<Handler>) -> Option<Handler> {
    use view::IntoHandler;
    (move |event: AnyEvent| {
        if !disabled {
            if let Some(handler) = &handler {
                handler.call(event.fired());
            }
        } else if prevent {
            event.prevent_default();
        }
    })
    .into_handler()
}

impl Line {
    /// Attributes and handlers; those of the caller run first.
    pub fn attrs(&self, disabled: bool, mut rest: Attrs) -> Attrs {
        let Line { list, node, highlighted, picks_on_release } = self.clone();
        let mut own = Attrs::new();
        let click = unless(disabled, true, rest.take_handler("click"));
        let click = then(click, |event: MouseEvent| focus_without_scrolling(&event.current::<HtmlElement>()));
        let key = rest.take_handler("keydown");
        let key = then(None, with!((list) move |event: KeyboardEvent| {
            if disabled {
                if event.key() != "Tab" {
                    event.prevent_default();
                }
            } else if let Some(key) = &key {
                key.call(event.fired());
            }
            press_key(&list, &event, disabled);
        }));
        let moved = then(rest.take_handler("mousemove"), with!((list) move |event: MouseEvent| {
            let element = event.current::<HtmlElement>();
            for submenu in list.open_submenus() {
                if submenu.trigger.borrow().as_ref() != Some(&element) {
                    submenu.close();
                }
            }
            list.moving.at_once.set(true);
            highlight(&list, &element);
        }));
        let focused = then(rest.take_handler("focusin"), with!((list) move |event: FocusEvent| {
            list.moving.at_once.set(true);
            let element = event.current::<HtmlElement>();
            // Back from the label of a submenu to its line: the highlight stays as it was.
            let from = event.related_target().and_then(|from| from.dyn_into::<web::Node>().ok());
            let is_back = from.is_some() && element.contains(from.as_ref());
            if !is_back || event.target_element().as_ref() != Some(&*element) {
                highlight(&list, &element);
            }
        }));
        let left = then(rest.take_handler("pointerleave"), with!((list) move |event: PointerEvent| {
            pointer_left(&list, &event);
        }));
        let released = then(rest.take_handler("mouseup"), move |event: MouseEvent| {
            if picks_on_release && event.button() == 2 && crate::utils::platform_helpers::is_apple_platform() {
                click_with(&event.current::<HtmlElement>(), 1, "mouse", |_| {});
            }
        });
        for name in ["mousedown", "keyup"] {
            own = own.on(name, unless(disabled, false, rest.take_handler(name)));
        }
        own = own.on("pointerdown", unless(disabled, true, rest.take_handler("pointerdown")));
        own.set("role", "menuitem")
            .set("tabindex", if highlighted { "0" } else { "-1" })
            .set("data-highlighted", highlighted.then_some(""))
            .set("aria-disabled", disabled.then_some("true"))
            .set("data-disabled", disabled.then_some(""))
            .on("click", click)
            .on("keydown", key)
            .on("mousemove", moved)
            .on("focusin", focused)
            .on("pointerleave", left)
            .on("mouseup", released)
            .merge(rest)
            .refer(node)
    }
}

fn highlight(list: &MenuRef, element: &HtmlElement) {
    if !list.is_open() {
        return;
    }
    if let Some(index) = list.index_of(element) {
        list.active.set(Some(index));
    }
}

fn pointer_left(list: &MenuRef, event: &PointerEvent) {
    if !list.is_open() || !list.moving.by_pointer.get() || event.pointer_type() == "touch" {
        return;
    }
    list.moving.at_once.set(true);
    let to = event.related_target().and_then(|to| to.dyn_into::<web::Element>().ok());
    if to.is_some_and(|to| list.index_of(&to).is_some()) {
        return;
    }
    focus::cancel_waiting();
    list.active.set(None);
    let popup = list.popup.borrow().clone();
    if let Some(popup) = popup {
        if focus::is_in(&popup) {
            focus_without_scrolling(&popup);
        }
    }
}

/// Enter and Space on the item itself are clicks.
fn press_key(list: &MenuRef, event: &KeyboardEvent, disabled: bool) {
    let key = event.key();
    let element = event.current::<HtmlElement>();
    if key == " " && list.typing.goes_on.get() {
        event.prevent_default();
        return;
    }
    if disabled || !matches!(key.as_str(), "Enter" | " ") || event.target_element().as_ref() != Some(&*element) {
        return;
    }
    event.prevent_default();
    let native = event.native().clone();
    click_with(&element, 0, "", move |init| {
        init.set_ctrl_key(native.ctrl_key());
        init.set_shift_key(native.shift_key());
        init.set_alt_key(native.alt_key());
        init.set_meta_key(native.meta_key());
    });
}

fn click_with(element: &HtmlElement, detail: i32, pointer: &str, more: impl FnOnce(&web::PointerEventInit)) {
    let init = web::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_composed(true);
    init.set_detail(detail);
    init.set_pointer_type(pointer);
    more(&init);
    if let Ok(click) = web::PointerEvent::new_with_event_init_dict("click", &init) {
        let _ = element.dispatch_event(&click);
    }
}

/// `use_context(&MENU)`; an item outside of a menu shows nothing.
fn use_list() -> Option<MenuRef> {
    use_context(&MENU)
}

#[component]
pub fn Item(#[default(Str::default())] label: Str, disabled: bool, children: Node, #[rest] rest: Attrs) -> Node {
    let Some(list) = use_list() else { return Node::default() };
    let line = use_line(&list, label, true);
    let id = use_menu_id();
    jsx! { <div id={id} {..line.attrs(disabled, rest)}>{children}</div> }
}

#[derive(Clone, Copy, PartialEq, Default)]
struct Ticked {
    on: bool,
    disabled: bool,
    highlighted: bool,
}
impl Ticked {
    fn attrs(self) -> Attrs {
        Attrs::new().set("data-checked", self.on.then_some("")).set("data-unchecked", (!self.on).then_some(""))
    }
}
static TICKED: Context<Ticked> = Context::new(Ticked::default);

#[component]
pub fn CheckboxItem(
    #[default(Str::default())] label: Str,
    checked: bool,
    on_checked_change: Option<Callback<bool>>,
    disabled: bool,
    children: Node,
    #[rest] mut rest: Attrs,
) -> Node {
    let Some(list) = use_list() else { return Node::default() };
    let line = use_line(&list, label, false);
    let id = use_menu_id();
    let click = then(rest.take_handler("click"), move |_: MouseEvent| {
        if let Some(change) = &on_checked_change {
            change.call(!checked);
        }
    });
    let ticked = Ticked { on: checked, disabled, highlighted: line.highlighted };
    let attrs = line.attrs(disabled, rest.on("click", click)).set("role", "menuitemcheckbox").merge(ticked.attrs());
    jsx! { <div id={id} aria-checked={if checked { "true" } else { "false" }} {..attrs}>{TICKED.provide(ticked, children)}</div> }
}

/// Always there, on or off (`keepMounted`).
#[component]
pub fn CheckboxItemIndicator(children: Node, #[rest] rest: Attrs) -> Node {
    let ticked = use_context(&TICKED);
    let attrs = ticked
        .attrs()
        .set("aria-hidden", "true")
        .set("data-disabled", ticked.disabled.then_some(""))
        .set("data-highlighted", ticked.highlighted.then_some(""));
    jsx! { <span {..attrs} {..rest}>{children}</span> }
}

static CHOSEN: Context<Option<Str>> = Context::new(|| None);

#[component]
pub fn RadioGroup(value: Option<Str>, children: Node, #[rest] rest: Attrs) -> Node {
    jsx! { <div role="group" {..rest}>{CHOSEN.provide(value, children)}</div> }
}

#[component]
pub fn RadioItem(value: Str, #[default(Str::default())] label: Str, disabled: bool, children: Node, #[rest] rest: Attrs) -> Node {
    let Some(list) = use_list() else { return Node::default() };
    let checked = use_context(&CHOSEN).as_ref() == Some(&value);
    let line = use_line(&list, label, false);
    let id = use_menu_id();
    let ticked = Ticked { on: checked, disabled, highlighted: line.highlighted };
    let attrs = line.attrs(disabled, rest).set("role", "menuitemradio").merge(ticked.attrs());
    jsx! { <div id={id} aria-checked={if checked { "true" } else { "false" }} {..attrs}>{children}</div> }
}

static GROUP_LABEL: Context<Option<State<Option<Str>>>> = Context::new(|| None);

#[component]
pub fn Group(children: Node, #[rest] rest: Attrs) -> Node {
    let label = use_state(|| None::<Str>);
    jsx! { <div role="group" aria-labelledby={label.get()} {..rest}>{GROUP_LABEL.provide(Some(label), children)}</div> }
}

#[component]
pub fn GroupLabel(children: Node, #[rest] rest: Attrs) -> Node {
    let id = use_menu_id();
    let group = use_context(&GROUP_LABEL);
    use_layout_effect(id.clone(), with!((id) move || {
        if let Some(group) = group {
            group.set(Some(id));
        }
        move || if let Some(group) = group { group.set(None) }
    }));
    jsx! { <div id={id} aria-hidden="true" {..rest}>{children}</div> }
}

#[component]
pub fn Separator(#[rest] rest: Attrs) -> Node {
    jsx! { <div role="separator" aria-orientation="horizontal" data-orientation="horizontal" {..rest} /> }
}
