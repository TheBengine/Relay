// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/StreamWatchHoverPopout.tsx

use super::hover_popout::HoverPopoutSurface;
use super::stream_watch_hover_card::StreamWatchHoverCard;
use crate::engine::connection::connection;
use crate::engine::stream_keys::parse_stream_key;
use crate::engine::voice_participant_identity::build_voice_participant_identity;
use crate::hooks::stream_preview::{can_view_stream_preview, use_stream_preview};
use crate::hooks::stream_watch::{apply_stream_watch_focus, is_connected_to, select_call_channel, use_stream_watch_state};
use crate::hooks::use_pending_voice_connection::use_pending_voice_connection;
use base::{tr, Id};
use ::state::voice_states;
use ui_base::floating::*;
use ui_base::state::overlay_stack::OVERLAY_STACK_BASE_Z_INDEX;
use view::prelude::*;

/// A small picture of the shared screen beside its only child, with a button to watch it.
#[component]
pub fn StreamWatchHoverPopout(stream_key: Str, guild: Option<Id>, channel: Option<Id>, children: Node, #[rest] rest: Attrs) -> Node {
    let open = use_state(|| false);
    let is_open = open.get();
    let set_open = use_callback((), move |change: OpenChange| open.set(change.open));
    let floating = use_floating(FloatingOptions {
        open: Some(is_open),
        on_open_change: Some(set_open),
        placement: Placement::RIGHT,
        middleware: vec![offset(16), flip(()), shift(8.0)],
        while_mounted: Some(AutoUpdate::default()),
        ..FloatingOptions::default()
    });
    let open_delay = use_callback((), |()| 200);
    let hover = use_hover(&floating, Hover { open_delay, close_delay: 150, safe_polygon: Some(4.0), ..Hover::default() });
    let focus = use_focus(&floating, true);
    let interactions = use_interactions([hover, focus]);

    let preview = use_stream_preview(is_open && can_view_stream_preview(guild, channel), &stream_key);
    let watch = use_stream_watch_state(stream_key.clone(), guild, channel);
    let shared_by = parse_stream_key(&stream_key).map(|parsed| parsed.connection);
    let state = shared_by.as_ref().and_then(|id| voice_states().get_voice_state_by_connection_id(id));
    let identity = state.zip(shared_by.as_ref()).map(|(state, id)| build_voice_participant_identity(state.user_id, id));
    let focus_stream = Callback::new(with!((identity) move |()| match &identity {
        Some(identity) => apply_stream_watch_focus(identity.clone(), guild, channel),
        None => select_call_channel(guild, channel),
    }));
    let pending = use_pending_voice_connection(guild, channel, with!((focus_stream) move || focus_stream.run()));

    let is_own = shared_by.is_some() && shared_by == connection().connection_id();
    let is_disabled = is_own || !watch.can_watch || watch.is_pending_join || watch.is_watching;
    let label = if is_own {
        tr!("You're streaming!")
    } else if watch.is_watching {
        tr!("Watching stream")
    } else {
        tr!("Watch stream")
    };
    let has_identity = identity.is_some();
    let on_watch = Callback::new(with!((watch, focus_stream, pending) move |()| {
        if is_disabled || !has_identity {
            return;
        }
        watch.start_watching();
        if is_connected_to(guild, channel) {
            focus_stream.run();
        } else {
            pending.mark_pending();
        }
    }));
    let is_watching = watch.is_watching;
    let on_preview_click = Callback::new(with!((on_watch) move |()| {
        if is_watching && has_identity {
            focus_stream.run();
        } else {
            on_watch.run();
        }
    }));
    let can_add = !is_own && !is_watching && !watch.is_pending_join && watch.watched_stream_count > 0;
    let add = can_add.then(|| (watch.watched_stream_count, Callback::new(with!((watch) move |()| watch.add_stream()))));

    let child = children.only();
    let mut own = child.attrs().chain(rest).refer(floating.set_reference.clone());
    if is_open {
        own = own.set("data-popout-open", "true");
    }
    let stop = |event: MouseEvent| event.stop_propagation();
    let surface = interactions.floating(Attrs::new().on("mousedown", stop).on("click", stop));
    jsx! {
        <>
            {child.with_own_attrs(interactions.reference(own))}
            <HoverPopoutSurface floating={floating} attrs={surface} zIndex={(OVERLAY_STACK_BASE_Z_INDEX - 2).to_string()}
                flx="voice.stream-watch-hover-popout.div">
                <StreamWatchHoverCard preview={preview} watchLabel={label} watchDisabled={is_disabled} isWatching={is_watching}
                    isSubmitting={watch.is_pending_join} onWatch={on_watch} onPreviewClick={on_preview_click} onAddStream={add} />
            </HoverPopoutSurface>
        </>
    }
}
