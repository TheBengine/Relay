// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popover/{PopoverDragClickUtils,PopoverFocusManagerUtils,PopoverReturnFocusUtils}.ts

use crate::floating::elements::listed;
use crate::floating::ReturnFocus;
use view::prelude::*;
use view::web::{Element, FocusOptions, Window};

const CLICK_DRAG_TOLERANCE_PX: i32 = 3;
const MENU_ITEMS: &str =
    "[data-roving-focus=\"true\"], [role=\"menuitem\"], [role=\"menuitemcheckbox\"], [role=\"menuitemradio\"]";

#[derive(Clone, Copy)]
pub(super) struct ClickStart {
    pub x: i32,
    pub y: i32,
    pub button: i16,
}

/// The pointer went on its way between down and up, for example to select text.
pub(super) fn is_drag_click(start: Option<ClickStart>, event: &web::MouseEvent) -> bool {
    let start = start.filter(|start| event.detail() != 0 && start.button == event.button());
    start.is_some_and(|start| {
        (event.client_x() - start.x).abs() > CLICK_DRAG_TOLERANCE_PX
            || (event.client_y() - start.y).abs() > CLICK_DRAG_TOLERANCE_PX
    })
}

/// What the focus may go to besides the popout itself.
pub(super) fn inside_elements(target: &Element, return_focus: Option<Element>) -> Vec<Element> {
    let titlebar = dom::document().query_selector("[data-native-titlebar]").ok().flatten();
    let mut all: Vec<Element> = Vec::new();
    for element in [Some(target.clone()), return_focus, titlebar].into_iter().flatten() {
        if element.is_connected() && !all.contains(&element) {
            all.push(element);
        }
    }
    all
}

pub(super) fn resolve_return_focus(
    restores: bool,
    keyboard_mode: bool,
    return_focus_ref: Option<ElementRef>,
    keyboard_dismiss: Ref<Option<HtmlElement>>,
    is_target_there: bool,
) -> ReturnFocus {
    if !restores && !keyboard_mode {
        return keyboard_dismiss.into();
    }
    let Some(to) = return_focus_ref else { return is_target_there.into() };
    let is_not_tabbable = to.get().is_some_and(|element| {
        element.has_attribute("tabindex") && element.unchecked_ref::<HtmlElement>().tab_index() < 0
    });
    if is_not_tabbable { ReturnFocus::Nothing } else { ReturnFocus::To(to) }
}

/// Remembers with every Escape who should get the focus back.
pub(super) fn observe_keyboard_dismiss(
    window: &Window,
    keyboard_dismiss: Ref<Option<HtmlElement>>,
    resolve: impl Fn() -> Option<HtmlElement> + 'static,
) -> Listener {
    Listener::with(window, "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
        if event.key() == "Escape" {
            keyboard_dismiss.set(resolve());
        }
    })
}

pub(super) fn focus_without_scrolling(element: &Element) {
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = element.unchecked_ref::<HtmlElement>().focus_with_options(&options);
}

/// Gives the focus to the first or last item of the menu in `root`.
pub(super) fn focus_menu_item(root: &Element, last: bool) -> bool {
    let is_menu = root.matches("[role=\"menu\"]").unwrap_or(false);
    let menu = if is_menu { Some(root.clone()) } else { root.query_selector("[role=\"menu\"]").ok().flatten() };
    let Some(menu) = menu else { return false };
    let mut items = listed(menu.query_selector_all(MENU_ITEMS)).into_iter().filter(|item| {
        // Only what can be disabled at all matches one of the two.
        if item.matches(":enabled,:disabled").unwrap_or(false) {
            !item.has_attribute("disabled")
        } else {
            item.get_attribute("aria-disabled").as_deref() != Some("true")
        }
    });
    let item = if last { items.last() } else { items.next() };
    if let Some(item) = &item {
        focus_without_scrolling(item);
    }
    item.is_some()
}
