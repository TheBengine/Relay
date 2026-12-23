// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageHoverState.ts

use super::message_hover_tracking::{register_message_hover_target, resolve_message_hover_targets_now};
use view::prelude::*;

pub struct MessageHoverState {
    pub is_hovering: bool,
    pub is_popout_open: bool,
    pub handle_popout_toggle: Callback<bool>,
}

pub fn use_message_hover_state(message: Ref<Option<HtmlElement>>, context_menu_open: bool) -> MessageHoverState {
    let is_hovering = use_state(|| false);
    let is_popout_open = use_state(|| false);
    let handle_popout_toggle = use_callback((), move |open: bool| is_popout_open.set(open));
    use_effect((), move || Some(register_message_hover_target(&message.get()?, move |hovered| is_hovering.set(hovered))));
    let is_overlay_open = context_menu_open || is_popout_open.get();
    let was_overlay_open = use_ref(|| false);
    use_layout_effect(is_overlay_open, move || {
        if was_overlay_open.replace(is_overlay_open) && !is_overlay_open {
            resolve_message_hover_targets_now();
        }
    });
    MessageHoverState { is_hovering: is_hovering.get(), is_popout_open: is_popout_open.get(), handle_popout_toggle }
}
