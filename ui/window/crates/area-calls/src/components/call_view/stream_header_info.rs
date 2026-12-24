// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{StreamFocusHeaderInfo.tsx, CompactVoiceCallStreamHeaderInfo.tsx}

use super::stream_info_pill::{use_stream_track_info, StreamInfoPill};
use super::tracks::TrackRef;
use crate::components::stream_spectators_popout::{use_stream_spectators, StreamSpectatorsPopout};
use crate::components::voice_participant_avatar_entries::use_voice_participant_avatar_entries;
use crate::engine::connection::connection;
use crate::engine::stream_keys::get_stream_key;
use crate::engine::voice_participant_identity::build_voice_participant_identity;
use crate::relay::participants::{relay_stream_key, VideoSource};
use crate::state::voice_call_layout::{voice_call_layout, LayoutMode, PinnedSource};
use base::{tr, Id};
use css::VoiceCallView as styles;
use shared::avatars::Avatar;
use shared::avatars::AvatarStack;
use std::rc::Rc;
use ::state::user::nickname_utils::get_nickname;
use ::state::{users, Channel};
use view::prelude::*;

/// Whose screen is shown large, and who watches it.
#[component]
pub fn StreamFocusHeaderInfo(channel: Rc<Channel>, streamer: Id, connection_id: Str, on_open_change: Callback<bool>) -> Node {
    let key = get_stream_key(channel.guild_id, Some(channel.id), &connection_id);
    let viewers = use_stream_spectators(Some(&key), streamer);
    let track_info = use_stream_track_info(Some(relay_stream_key(streamer, VideoSource::ScreenShare)));
    let Some(user) = users().get_user(streamer) else { return Node::Empty };
    let name = get_nickname(&user, channel.guild_id, Some(channel.id));
    let spectators = (!viewers.is_empty()).then(|| {
        let users: Vec<_> = viewers.iter().map(|viewer| viewer.user.clone()).collect();
        jsx! {
            <StreamSpectatorsPopout spectators={viewers} guild={channel.guild_id} channel={Some(channel.id)} onOpenChange={Some(on_open_change)}>
                <div className={styles::streamFocusSpectators} data-flx="voice.stream-focus-header-info.stream-focus-spectators">
                    <AvatarStack size={20} maxVisible={5} users={users} guildId={channel.guild_id} channelId={Some(channel.id)}
                        showTooltips={false} />
                </div>
            </StreamSpectatorsPopout>
        }
    });
    jsx! {
        <div className={styles::streamFocusInfo} data-flx="voice.stream-focus-header-info.stream-focus-info">
            <div className={styles::streamFocusStreamer} data-flx="voice.stream-focus-header-info.stream-focus-streamer">
                <Avatar user={user} size={20} guildId={channel.guild_id} data-flx="voice.stream-focus-header-info.avatar" />
                <span className={styles::streamFocusStreamerName} data-flx="voice.stream-focus-header-info.stream-focus-streamer-name">
                    {tr!("{streamerDisplayName}'s screen", streamerDisplayName = name)}
                </span>
                {track_info.map(|info| jsx! { <StreamInfoPill info={info} className={Some(styles::streamFocusTrackInfo.into())} /> })}
            </div>
            {spectators}
        </div>
    }
}

/// The same for the header of a channel page.
#[component]
pub fn CompactVoiceCallStreamHeaderInfo(channel: Rc<Channel>, on_open_change: Callback<bool>) -> Node {
    let entries = use_voice_participant_avatar_entries(channel.guild_id, Some(channel.id));
    let layout = voice_call_layout();
    let (pinned, source) = (layout.pinned_participant_identity(), layout.pinned_participant_source());
    let is_screen = pinned.is_none() || source == Some(PinnedSource::ScreenShare);
    if layout.layout_mode() != LayoutMode::Focus || !is_screen || !connection().connected() {
        return Node::Empty;
    }
    let sharing: Vec<_> = entries.into_iter().filter(|entry| entry.has_screen_share).collect();
    let is_pinned = |user: Id, connection: &Str| pinned.as_ref() == Some(&build_voice_participant_identity(user, connection));
    let Some(entry) = sharing.iter().find(|entry| is_pinned(entry.user.id, &entry.connection)).or(sharing.first()) else {
        return Node::Empty;
    };
    jsx! {
        <StreamFocusHeaderInfo channel={channel} streamer={entry.user.id} connectionId={entry.connection.clone()} onOpenChange={on_open_change} />
    }
}

pub fn of_track(channel: &Rc<Channel>, track: &TrackRef, on_open_change: Callback<bool>) -> Node {
    jsx! {
        <StreamFocusHeaderInfo channel={channel.clone()} streamer={track.participant.user}
            connectionId={track.participant.connection.clone()} onOpenChange={on_open_change} />
    }
}
