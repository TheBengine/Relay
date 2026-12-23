// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/utils/KeyboardContextMenu.ts

use view::prelude::*;
use view::web::MouseEventInit;

const CONTEXT_MENU_POINTER_INSET_PX: f64 = 16.0;

/// Right-clicks what has the focus; answers whether something took it.
pub fn open_context_menu_for_focused_element() -> bool {
    let target = dom::document().active_element().and_then(|target| target.dyn_into::<HtmlElement>().ok());
    let Some(target) = target.filter(|target| *target != dom::body()) else { return false };
    let rect = target.get_bounding_client_rect();
    let init = MouseEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_composed(true);
    init.set_view(Some(&dom::window()));
    init.set_button(2);
    init.set_client_x((rect.left() + (rect.width() / 2.0).min(CONTEXT_MENU_POINTER_INSET_PX)) as i32);
    init.set_client_y((rect.top() + (rect.height() / 2.0).min(CONTEXT_MENU_POINTER_INSET_PX)) as i32);
    let Ok(event) = web::MouseEvent::new_with_mouse_event_init_dict("contextmenu", &init) else { return false };
    let _ = target.dispatch_event(&event);
    event.default_prevented()
}
