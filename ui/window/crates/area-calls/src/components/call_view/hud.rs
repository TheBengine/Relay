// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{compact_voice_call_view/CompactVoiceCallViewInner.tsx, VoiceCallView.tsx}

//! What both sizes of the call view share: when its buttons show, and who is opened up in the grid.

use base::Id;
use ui::state::context_menu::context_menu;
use view::prelude::*;

const HUD_IDLE_TIMEOUT_MS: i32 = 2500;
const CHROME_PIN_RELEASE_DELAY_MS: i32 = 320;

/// The colours of a call: always dark.
pub fn call_surface() -> Str {
    cx!["theme-dark", css::StageTokens::tokens, css::StageTokens::surface]
}

#[derive(Clone, PartialEq)]
pub struct Hud {
    /// The pointer moved here a moment ago.
    pub is_pointer_active: bool,
    /// Something it opened is open.
    pub is_pinned: bool,
    pub on_activity: Callback<PointerEvent>,
    pub on_leave: Callback<PointerEvent>,
}

/// `wants_pinned`: besides a menu of something in here. `is_busy`: the pointer may leave without hiding anything.
pub fn use_hud(container: Ref<Option<HtmlElement>>, wants_pinned: bool, is_busy: bool) -> Hud {
    let target = context_menu().current().and_then(|menu| menu.target);
    let is_menu_open = container.get().zip(target).is_some_and(|(container, target)| container.contains(Some(&target)));
    let wants_pinned = wants_pinned || is_menu_open;
    let is_active = use_state(|| false);
    let is_pinned = use_state(|| wants_pinned);
    let idle = use_ref(|| None::<Timer>);
    let wake = move || {
        is_active.set(true);
        idle.set(Some(Timer::after(HUD_IDLE_TIMEOUT_MS, move || is_active.set(false))));
    };
    use_effect(wants_pinned, move || {
        if wants_pinned {
            is_pinned.set(true);
            return None;
        }
        Some(Timer::after(CHROME_PIN_RELEASE_DELAY_MS, move || {
            if container.get().is_some_and(|container| container.matches(":hover").unwrap_or(false)) {
                wake();
            }
            is_pinned.set(false);
        }))
    });
    use_effect((), move || move || idle.set(None));
    let on_activity = Callback::new(move |e: PointerEvent| {
        if e.pointer_type() != "touch" {
            wake();
        }
    });
    let on_leave = Callback::new(move |e: PointerEvent| {
        if e.pointer_type() != "touch" && !is_busy {
            idle.set(None);
            is_active.set(false);
        }
    });
    Hud { is_pointer_active: is_active.get(), is_pinned: is_pinned.get(), on_activity, on_leave }
}

/// Whose devices each have a tile of their own, and what changes it.
pub fn use_expanded_users() -> (Vec<Id>, Callback<Id>) {
    let expanded = use_state(Vec::<Id>::new);
    let toggle = use_callback((), move |user: Id| {
        expanded.update(|expanded| match expanded.iter().position(|known| *known == user) {
            Some(at) => {
                expanded.remove(at);
            }
            None => expanded.push(user),
        });
    });
    (expanded.get(), toggle)
}
