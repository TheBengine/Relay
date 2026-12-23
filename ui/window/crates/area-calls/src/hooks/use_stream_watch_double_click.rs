// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/hooks/useStreamWatchDoubleClick.ts

use super::stream_watch::{is_connected_to, StreamWatchState};
use super::use_pending_voice_connection::use_pending_voice_connection;
use crate::state::voice_call_layout::{voice_call_layout, LayoutMode, PinnedSource};
use base::{Id, Str};
use host::timers::now;
use std::rc::Rc;
use view::prelude::*;

const DOUBLE_CLICK_MS: f64 = 300.0;

/// Two clicks on somebody who shares a screen watch it. Answers `onClick` and `onDoubleClick`.
pub fn use_stream_watch_double_click(
    identity: Option<Str>,
    guild: Option<Id>,
    channel: Option<Id>,
    watch: StreamWatchState,
    on_navigate_to_watch: impl Fn() + 'static,
) -> (Callback<MouseEvent>, Callback<MouseEvent>) {
    let last_click = use_ref(|| 0.0_f64);
    let is_connected = is_connected_to(guild, channel);
    let navigate = Rc::new(on_navigate_to_watch);
    let pending = use_pending_voice_connection(guild, channel, with!((navigate) move || navigate()));
    let on_click = Callback::new(with!((identity) move |e: MouseEvent| {
        let since = now() - last_click.replace(now());
        let Some(identity) = identity.clone().filter(|_| since < DOUBLE_CLICK_MS) else { return };
        e.prevent_default();
        e.stop_propagation();
        ui_base::state::popout::popouts().close_all();
        watch.start_watching();
        voice_call_layout().set_layout_mode(LayoutMode::Focus);
        voice_call_layout().set_pinned_participant(Some(identity), Some(PinnedSource::ScreenShare));
        if is_connected {
            navigate();
        } else if channel.is_some() {
            pending.mark_pending();
        }
    }));
    let on_double_click = Callback::new(move |e: MouseEvent| {
        if identity.is_some() {
            e.prevent_default();
            e.stop_propagation();
        }
    });
    (on_click, on_double_click)
}
