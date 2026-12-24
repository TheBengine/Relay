// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/menu/{submenu-root,submenu-trigger} and floating-ui-react/hooks/useClick

use super::focus;
use super::hover;
use super::items::use_line;
use super::keys;
use super::state::{use_menu_id, MenuRef, MENU};
use view::prelude::*;
use view::Handler;

/// Around a [`SubmenuTrigger`] and the portal with the submenu.
#[component]
pub fn SubmenuRoot(children: Node) -> Node {
    let parent = use_context(&MENU);
    let id = use_menu_id();
    let menu = use_memo((), move || MenuRef::new(parent, &id, id.clone()));
    use_layout_effect((), with!((menu) move || {
        menu.made();
        move || {
            menu.close();
            menu.gone();
        }
    }));
    MENU.provide(Some(menu), children)
}

#[component]
pub fn SubmenuTrigger(
    #[default(Str::default())] label: Str,
    disabled: bool,
    children: Node,
    #[rest] mut rest: Attrs,
) -> Node {
    let Some((menu, list)) = use_context(&MENU).and_then(|menu| menu.parent.clone().map(|list| (menu, list))) else {
        return Node::default();
    };
    let line = use_line(&list, label, false);
    let id = use_menu_id();
    let node = line.node;
    let highlighted = line.highlighted;
    let open = menu.open.get();
    let hover_enabled = menu.hover.enabled.get() && !disabled;
    use_layout_effect((), with!((menu) move || {
        menu.trigger.replace(node.get());
    }));
    use_effect(hover_enabled, with!((menu) move || {
        node.get().filter(|_| hover_enabled).map(|trigger| hover::watch_trigger(&menu, &trigger))
    }));

    // The kind of pointer that pressed last; a click after it was dealt with already.
    let pressed_by = use_ref(|| None::<String>);
    let presses = use_ref(|| None::<Frame>);
    let on = |name: &str, own: Option<Handler>, rest: &mut Attrs| Handler::both(rest.take_handler(name), own);
    use view::IntoHandler;

    let key = with!((menu) move |event: KeyboardEvent| {
        pressed_by.set(None);
        if menu.is_open() {
            keys::type_ahead(&menu, &event);
        }
        menu.moving.by_pointer.set(false);
        let key = event.key();
        let opens = keys::opens(&key);
        if opens || key == "Enter" || key == " " {
            menu.moving.start_at_first.set(true);
        }
        if opens {
            event.prevent_default();
            event.stop_propagation();
            if menu.is_open() {
                menu.active.set(keys::first_enabled(&menu));
            } else if !disabled {
                menu.open_by("keydown".into(), false);
            }
        }
    });
    let click = with!((menu) move |event: MouseEvent| {
        if disabled || pressed_by.take().is_some() {
            return;
        }
        toggle(&menu, &["click", "mousedown", "keydown", "keyup"], "click", event.detail() == 0);
    });
    let pointer_down = with!((menu) move |event: PointerEvent| {
        menu.hover.is_touch.set(event.pointer_type() == "touch");
        pressed_by.set(Some(event.pointer_type()));
    });
    let pointer_enter = with!((menu) move |event: PointerEvent| menu.hover.is_touch.set(event.pointer_type() == "touch"));
    // The mouse opens by hovering; a finger opens and closes by pressing.
    let mouse_down = with!((menu) move |event: MouseEvent| {
        let by_mouse = pressed_by.with(|kind| kind.as_deref().is_none_or(|kind| kind != "touch"));
        if event.button() == 0 && !by_mouse {
            let press = with!((menu) move |_| toggle(&menu, &["click", "mousedown"], "mousedown", false));
            presses.set(Some(Frame::next(press)));
        }
    });
    let mouse_move = with!((menu) move |event: MouseEvent| {
        menu.hover.moved.set(true);
        if !disabled {
            menu.pointer_moves(&event);
        }
    });
    let mouse_enter = with!((list) move |event: MouseEvent| {
        if let Some(index) = list.index_of(&event.current_target()) {
            list.active.set(Some(index));
        }
    });
    let focus_in = with!((menu) move |event: FocusEvent| {
        if menu.is_open() && event.target_element() == Some(event.current_target()) {
            menu.active.set(None);
        }
    });
    let focus_out = with!((menu, list) move |event: FocusEvent| {
        if highlighted {
            list.active.set(None);
        }
        let to = event.related_target().and_then(|to| to.dyn_into::<web::Node>().ok());
        focus_left_trigger(&menu, to);
    });
    let key = on("keydown", key.into_handler(), &mut rest);
    let click = on("click", click.into_handler(), &mut rest);
    let pointer_down = on("pointerdown", pointer_down.into_handler(), &mut rest);
    let pointer_enter = on("pointerenter", pointer_enter.into_handler(), &mut rest);
    let mouse_down = on("mousedown", mouse_down.into_handler(), &mut rest);
    let mouse_move = on("mousemove", mouse_move.into_handler(), &mut rest);
    let mouse_enter = on("mouseenter", mouse_enter.into_handler(), &mut rest);
    let focus_in = on("focusin", focus_in.into_handler(), &mut rest);
    let focus_out = on("focusout", focus_out.into_handler(), &mut rest);
    let rest = rest
        .on("keydown", key)
        .on("click", click)
        .on("pointerdown", pointer_down)
        .on("pointerenter", pointer_enter)
        .on("mousedown", mouse_down)
        .on("mousemove", mouse_move)
        .on("mouseenter", mouse_enter)
        .on("focusin", focus_in)
        .on("focusout", focus_out);
    jsx! {
        <div id={id} aria-haspopup="menu" aria-expanded={if open { "true" } else { "false" }}
            {..line.attrs(disabled, rest)}
            aria-controls={open.then(|| menu.popup_id.clone())} data-popup-open={open.then_some("")}
            tabIndex={if open || highlighted { 0 } else { -1 }}>
            {children}
        </div>
    }
}

/// Closes what a press opened. What the pointer opened by hovering stays, as if it had been pressed.
fn toggle(menu: &MenuRef, presses: &[&str], kind: &str, instant: bool) {
    let by_press = menu.opened_by.borrow().as_deref().is_some_and(|opened| presses.contains(&opened));
    if menu.is_open() && by_press {
        menu.close();
    } else {
        menu.open_by(kind.into(), instant);
    }
}

/// The focus went on to something that has nothing to do with the submenu.
fn focus_left_trigger(menu: &MenuRef, to: Option<web::Node>) {
    let Some(to) = to else { return };
    let inside = |element: &std::cell::RefCell<Option<HtmlElement>>| {
        element.borrow().as_ref().is_some_and(|element| element.contains(Some(&to)))
    };
    if !menu.is_open() || inside(&menu.trigger) || inside(&menu.portal) || inside(&menu.positioner) {
        return;
    }
    let mut above = menu.parent.clone();
    while let Some(list) = above {
        let is = |element: &std::cell::RefCell<Option<HtmlElement>>| {
            element.borrow().as_ref().is_some_and(|element| ***element == to)
        };
        if is(&list.popup) || is(&list.trigger) {
            return;
        }
        above = list.parent.clone();
    }
    let guard = to.dyn_ref::<web::Element>().is_some_and(|to| to.has_attribute("data-base-ui-focus-guard"));
    if guard || focus::was_before(&to) {
        return;
    }
    let menu = menu.clone();
    view::queue_microtask(move || menu.close());
}
