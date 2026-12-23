// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/hooks/useControlsVisibility.ts and MediaControlsVisibilityStateMachine.ts

use view::prelude::*;

/// Whether the bar at the bottom of a video shows, and what the pointer does to it.
#[derive(Clone)]
pub struct ControlsVisibility {
    pub visible: bool,
    pub show: Callback,
    pub on_mouse_move: Callback,
    pub on_mouse_enter: Callback,
    pub on_mouse_leave: Callback,
}

pub fn use_controls_visibility(autohide_ms: i32, is_playing: bool, is_interacting: bool) -> ControlsVisibility {
    let is_hidden = use_state(|| false);
    let timer = use_ref(|| None::<Timer>);
    let may_hide = is_playing && !is_interacting;
    let show = use_callback((autohide_ms, may_hide), move |()| {
        is_hidden.set(false);
        timer.set(may_hide.then(|| Timer::after(autohide_ms, move || is_hidden.set(true))));
    });
    use_effect((autohide_ms, may_hide), with!((show) move || {
        if may_hide {
            timer.set(Some(Timer::after(autohide_ms, move || is_hidden.set(true))));
        } else {
            show.run();
        }
        move || timer.set(None)
    }));
    let on_mouse_leave = use_callback(may_hide, move |()| {
        timer.set(None);
        if may_hide {
            is_hidden.set(true);
        }
    });
    ControlsVisibility {
        visible: !may_hide || !is_hidden.get(),
        show: show.clone(),
        on_mouse_move: show.clone(),
        on_mouse_enter: show,
        on_mouse_leave,
    }
}
