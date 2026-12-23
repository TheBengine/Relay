// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/hooks/usePendingVoiceConnection.tsx

use crate::engine::connection::{connection, Place};
use crate::engine::media_engine::{media_engine, ConnectOptions};
use base::{tr, Id, Str};
use rx::untracked;
use ui::commands::modal_commands::{modal, push};
use ui::dialogs::ConfirmModal;
use ui::utils::work;
use ui_base::accessibility::accessibility;
use view::prelude::*;

/// Followed while drawing: is this window on its way into that channel?
pub fn is_voice_connection_pending(guild: Option<Id>, channel: Id) -> bool {
    connection().with(|state| state.connecting && state.place() == Some(Place { guild, channel }))
}

pub fn start_connection(guild: Option<Id>, channel: Id, skip_confirm: bool, initial_viewer_stream_keys: Vec<Str>) {
    let state = untracked(|| connection().state());
    if state.place() == Some(Place { guild, channel }) && (state.connected || state.connecting) {
        return;
    }
    let connect = move || {
        let options = ConnectOptions { initial_viewer_stream_keys: initial_viewer_stream_keys.clone(), ..Default::default() };
        media_engine().connect_to_voice_channel(guild, channel, options);
    };
    if guild.is_none() || skip_confirm || !untracked(|| accessibility().confirm_before_joining_voice_channels()) {
        connect();
        return;
    }
    let connect = std::rc::Rc::new(connect);
    push(modal(move || {
        let connect = connect.clone();
        jsx! {
            <ConfirmModal title={tr!("Join voice channel")} description={tr!("Join this voice channel?")} primaryText={tr!("Join voice channel")}
                onPrimary={move |_: bool| { let connect = connect.clone(); work(async move { connect() }) }} />
        }
    }));
}
