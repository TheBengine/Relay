// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{useVoiceCallTracksAndLayout.ts, usePinnedTrackRef.ts,
// VoiceCallTrackPartition.ts, VoiceParticipantRenderUtils.ts}

use super::consolidation::{consolidate_voice_grid_tracks, GridEntry};
use crate::engine::connection::connection;
use crate::engine::stream_keys::get_stream_key;
use crate::engine::stream_watch::stream_watch;
use crate::engine::voice_participant_identity::parse_voice_participant_identity;
use crate::relay::participants::{participants, CallParticipant, VideoSource};
use crate::state::call_media_prefs::call_media_prefs;
use crate::state::voice_call_layout::{voice_call_layout, LayoutMode, PinnedSource};
use crate::state::voice_settings::{voice_settings, ViewSetting};
use base::{Id, Str};
use std::cmp::{Ordering, Reverse};
use std::collections::HashMap;
use std::rc::Rc;
use ::state::voice::voice_participant_sort_utils::VoiceParticipantSortSnapshot;
use ::state::{users, voice_states, Channel};
use view::prelude::*;

const SPEAKER_PRIORITY_HOLD_MS: f64 = 4500.0;

/// One picture of a call, or the place of one.
#[derive(Clone, PartialEq, Debug)]
pub struct TrackRef {
    pub participant: CallParticipant,
    pub source: VideoSource,
    /// There is a picture; otherwise the tile shows who it is.
    pub published: bool,
}

impl VideoSource {
    pub fn name(self) -> &'static str {
        match self {
            Self::Camera => "camera",
            Self::ScreenShare => "screen_share",
        }
    }
    pub fn pinned(self) -> PinnedSource {
        match self {
            Self::Camera => PinnedSource::Camera,
            Self::ScreenShare => PinnedSource::ScreenShare,
        }
    }
}

impl TrackRef {
    pub fn key(&self) -> Str {
        format!("{}-{}", self.participant.identity, self.source.name()).into()
    }
    pub fn is(&self, other: &TrackRef) -> bool {
        self.participant.identity == other.participant.identity && self.source == other.source
    }
    fn member(&self) -> (Str, Id) {
        (format!("{}:{}", self.participant.user, self.participant.connection).into(), self.participant.user)
    }
}

#[derive(Clone, PartialEq)]
pub struct CallTracks {
    pub layout_mode: LayoutMode,
    pub pinned_identity: Option<Str>,
    pub has_screen_share: bool,
    pub cameras_all: Vec<TrackRef>,
    pub screens: Vec<TrackRef>,
    pub cameras_shown: Vec<TrackRef>,
    pub grid_entries: Vec<GridEntry>,
    pub focus_main: Option<TrackRef>,
    pub carousel: Vec<TrackRef>,
    pub participant_count: usize,
}

/// Since when somebody was heard, and as which one.
#[derive(Default)]
struct Activity {
    states: HashMap<Str, (f64, u32)>,
    next_order: u32,
}

/// Those who share or speak first, held for a while after the last word.
fn put_speakers_first(activity: &mut Activity, tracks: Vec<TrackRef>, now: f64, compare: impl Fn(&TrackRef, &TrackRef) -> Ordering) -> Vec<TrackRef> {
    let mut ranked: Vec<(u8, u32, TrackRef)> = Vec::new();
    activity.states.retain(|key, _| tracks.iter().any(|track| track.key() == *key));
    for track in tracks {
        let key = track.key();
        let user = track.participant.user;
        let is_streaming = track.source == VideoSource::ScreenShare || track.participant.screen_share;
        let is_speaking = participants().is_speaking(user);
        let heard_at = if is_speaking { now } else { participants().last_spoke_at(user) };
        if heard_at > 0.0 {
            let order = activity.next_order;
            let state = activity.states.entry(key.clone()).or_insert_with(|| (heard_at, order));
            state.0 = state.0.max(heard_at);
            if state.1 == order {
                activity.next_order += 1;
            }
        }
        if activity.states.get(&key).is_some_and(|(at, _)| now - at > SPEAKER_PRIORITY_HOLD_MS) {
            activity.states.remove(&key);
        }
        let known = activity.states.get(&key);
        let priority = match (is_streaming, is_speaking, known) {
            (true, ..) => 3,
            (_, true, _) => 2,
            (_, _, Some(_)) => 1,
            _ => 0,
        };
        ranked.push((priority, known.map_or(u32::MAX, |(_, order)| *order), track));
    }
    if activity.states.is_empty() {
        activity.next_order = 0;
    }
    ranked.sort_by(|a, b| {
        let by_order = if a.0 > 0 || b.0 > 0 { a.1.cmp(&b.1) } else { Ordering::Equal };
        b.0.cmp(&a.0).then(by_order).then_with(|| compare(&a.2, &b.2))
    });
    ranked.into_iter().map(|(_, _, track)| track).collect()
}

fn find(tracks: &[TrackRef], identity: &str) -> Option<TrackRef> {
    tracks.iter().find(|track| *track.participant.identity == *identity).cloned()
}

fn pinned_track(screens: &[TrackRef], cameras: &[TrackRef], identity: Option<&Str>, source: Option<PinnedSource>) -> Option<TrackRef> {
    let identity = identity?;
    let of_source = |track: &&TrackRef| track.participant.identity == *identity && Some(track.source.pinned()) == source;
    screens.iter().chain(cameras).find(of_source).cloned().or_else(|| find(screens, identity)).or_else(|| find(cameras, identity))
}

/// Who and what the call view shows, and in what order.
pub fn use_voice_call_tracks_and_layout(channel: &Rc<Channel>, expanded_users: &[Id]) -> CallTracks {
    let sort_snapshot = use_ref(VoiceParticipantSortSnapshot::default);
    let activity = use_ref(Activity::default);
    let (guild, id) = (channel.guild_id, channel.id);
    let layout = voice_call_layout();
    let (layout_mode, pinned_identity, pinned_source) =
        (layout.layout_mode(), layout.pinned_participant_identity(), layout.pinned_participant_source());
    let call = connection().state();
    let own_connection = call.connection.clone();

    let people: Vec<CallParticipant> =
        participants().all().into_iter().filter(|it| users().get_user(it.user).is_some()).collect();
    let participant_count = people.len();
    let flagged = |participant: &CallParticipant| {
        let state = voice_states().get_voice_state_by_connection_id(&participant.connection);
        state.is_some_and(|state| state.self_stream.or(false) && state.channel_id.cloned() == Some(id))
    };
    let watched = stream_watch().keys();
    let is_watched = |track: &TrackRef| watched.contains(&get_stream_key(guild, Some(id), &track.participant.connection));
    let mut cameras_all: Vec<TrackRef> = people
        .iter()
        .map(|it| TrackRef { participant: it.clone(), source: VideoSource::Camera, published: it.camera })
        .collect();
    let mut screens: Vec<TrackRef> = people
        .iter()
        .filter(|it| if it.is_local { it.screen_share } else { flagged(it) })
        .map(|it| TrackRef { participant: it.clone(), source: VideoSource::ScreenShare, published: it.screen_share })
        .collect();
    let active_screens: Vec<Str> = screens.iter().map(|track| track.participant.connection.clone()).collect();

    let members: Vec<(Str, Id)> = cameras_all.iter().chain(&screens).map(TrackRef::member).collect();
    sort_snapshot.update(|snapshot| snapshot.sync(&members, guild, Some(id)));
    let compare = |a: &TrackRef, b: &TrackRef| sort_snapshot.with(|snapshot| snapshot.compare(&a.member(), &b.member()));
    cameras_all.sort_by(compare);

    let settings = voice_settings();
    let shows_previews = settings.is(ViewSetting::ShowScreenSharePreviews);
    let shows_own_screen = settings.is(ViewSetting::ShowMyOwnScreenShare);
    let shows_own_camera = settings.is(ViewSetting::ShowMyOwnCamera);
    let cameras_shown: Vec<TrackRef> = if settings.is(ViewSetting::ShowNonVideoParticipants) {
        cameras_all.clone()
    } else {
        cameras_all.iter().filter(|track| track.published).cloned().collect()
    };
    screens.retain(|track| (shows_previews || track.participant.is_local || is_watched(track)) && (shows_own_screen || !track.participant.is_local));
    screens.sort_by(compare);
    let has_screen_share = !screens.is_empty();

    let grid_tracks: Vec<TrackRef> = screens.iter().chain(&cameras_shown).cloned().collect();
    let grid_tracks = if settings.is(ViewSetting::PrioritizeSpeakingParticipants) {
        activity.update(|activity| put_speakers_first(activity, grid_tracks, host::timers::now(), compare))
    } else {
        activity.set(Activity::default());
        grid_tracks
    };

    let camera_base = if cameras_shown.is_empty() { &cameras_all } else { &cameras_shown };
    // Who speaks is asked for only where it decides, so that the view is not drawn again at every word.
    let is_focus = layout_mode == LayoutMode::Focus;
    let pinned = if is_focus { pinned_track(&screens, &cameras_all, pinned_identity.as_ref(), pinned_source) } else { None };
    let default_focus = (is_focus && (pinned.is_none() || pinned_identity.is_none())).then(|| {
        screens.first().cloned().or_else(|| {
            let mut by_word = camera_base.clone();
            by_word.sort_by(|a, b| {
                let rank = |track: &TrackRef| (participants().is_speaking(track.participant.user), participants().last_spoke_at(track.participant.user));
                let (a_rank, b_rank) = (rank(a), rank(b));
                Reverse(a_rank.0).cmp(&Reverse(b_rank.0)).then(b_rank.1.total_cmp(&a_rank.1)).then_with(|| compare(a, b))
            });
            by_word.first().cloned()
        })
    });
    let default_focus = default_focus.flatten();
    let focus_main = if is_focus { pinned.or_else(|| default_focus.clone()) } else { None };
    let carousel: Vec<TrackRef> = screens.iter().chain(camera_base).cloned().collect();

    use_effect((active_screens.clone(), watched, guild, id), move || {
        stream_watch().prune_inactive(guild, id, |connection| active_screens.iter().any(|known| **known == *connection));
    });
    let own_camera = cameras_all.iter().find(|track| track.participant.is_local).map(|track| (track.participant.identity.clone(), track.published));
    use_effect((own_camera.clone(), shows_own_camera, own_connection.clone()), with!((own_connection) move || {
        if let (Some((identity, published)), Some(call)) = (own_camera, own_connection) {
            call_media_prefs().set_video_disabled(&call, &identity, !shows_own_camera && published);
        }
    }));
    use_effect((shows_own_screen, own_connection.clone(), pinned_identity.clone(), pinned_source), with!((own_connection, pinned_identity) move || {
        let pinned = pinned_identity.as_deref().and_then(|identity| parse_voice_participant_identity(identity).1);
        if !shows_own_screen && pinned_source == Some(PinnedSource::ScreenShare) && pinned.is_some() && pinned == own_connection {
            voice_call_layout().set_pinned_participant(None, None);
        }
    }));
    // Whoever left the call is no longer in front.
    let is_pinned_gone = pinned_identity.as_ref().is_some_and(|pinned| {
        !cameras_all.is_empty()
            && !cameras_all.iter().any(|track| track.participant.identity == *pinned)
            && parse_voice_participant_identity(pinned)
                .1
                .and_then(|connection| voice_states().get_voice_state_by_connection_id(&connection))
                .is_none_or(|state| state.channel_id.cloned() != Some(id))
    });
    use_effect(is_pinned_gone, move || {
        if is_pinned_gone {
            voice_call_layout().set_pinned_participant(None, None);
        }
    });
    let to_pin = default_focus.filter(|track| is_focus && pinned_identity.is_none() && track.published);
    use_effect(to_pin.clone(), move || {
        if let Some(track) = to_pin {
            voice_call_layout().set_pinned_participant(Some(track.participant.identity.clone()), Some(track.source.pinned()));
        }
    });

    CallTracks {
        layout_mode,
        pinned_identity,
        has_screen_share,
        cameras_all,
        screens,
        cameras_shown,
        grid_entries: consolidate_voice_grid_tracks(&grid_tracks, expanded_users),
        focus_main,
        carousel,
        participant_count,
    }
}
