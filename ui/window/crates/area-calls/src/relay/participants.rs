// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/voice/RelayVoiceEngine.ts

// The present window hides this behind a room of its call library. Here it is said plainly: who is in the call comes
// from the voice states, who speaks and which pictures arrive from Relay's engine.

use crate::engine::connection::connection;
use crate::engine::voice_participant_identity::build_voice_participant_identity;
use base::{Id, Str};
use rx::{batch, Obs, ObsMap, ObsSet};
use serde_json::Value;
use ::state::{users, voice_states};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum VideoSource {
    Camera,
    ScreenShare,
}

/// How Relay names the pictures of a person: `<user>:camera`, `<user>:screen`.
pub fn relay_stream_key(user: Id, source: VideoSource) -> Str {
    let source = if source == VideoSource::Camera { "camera" } else { "screen" };
    format!("{user}:{source}").into()
}

#[derive(Clone, PartialEq, Debug)]
pub struct CallParticipant {
    pub identity: Str,
    pub user: Id,
    pub connection: Str,
    pub is_local: bool,
    pub muted: bool,
    pub camera: bool,
    pub screen_share: bool,
}

#[derive(Default)]
pub struct Participants {
    speaking: ObsSet<Id>,
    /// Streams Relay decodes now.
    live: ObsSet<Str>,
    thumbnails: Obs<u32>,
    last_spoke_at: ObsMap<Id, f64>,
    started: Cell<bool>,
}

impl Participants {
    pub fn start(&'static self) {
        if !self.started.replace(true) {
            host::relay::on_topic("call", |event| self.apply(event)).forever();
            super::frame_tracks::frame_tracks().start();
        }
    }
    fn apply(&self, event: &Value) {
        match event.get("type").and_then(Value::as_str) {
            Some("speaking") => {
                let users = event.get("users").and_then(Value::as_array);
                let users: Vec<Id> = users.into_iter().flatten().filter_map(|id| id.as_str()?.parse().ok()).collect();
                let now = host::timers::now();
                rx::untracked(|| self.speaking.values())
                    .iter()
                    .chain(&users)
                    .for_each(|user| {
                        self.last_spoke_at.insert(*user, now);
                    });
                self.speaking.replace(users);
            }
            Some("stream") => {
                let Some(stream) = event.get("stream").and_then(Value::as_str) else { return };
                let stream = Str::from(stream.to_owned());
                if event.get("active").and_then(Value::as_bool) == Some(true) {
                    self.live.insert(stream);
                } else {
                    self.live.remove(&stream);
                }
            }
            Some("thumbnails") => self.thumbnails.update(|count| *count += 1),
            _ => {}
        }
    }
    pub fn clear(&self) {
        super::frame_tracks::frame_tracks().end_all();
        batch(|| {
            self.speaking.clear();
            self.live.clear();
            self.last_spoke_at.clear();
        });
    }

    /// 0: not in this call yet.
    pub fn last_spoke_at(&self, user: Id) -> f64 {
        self.last_spoke_at.get(&user).unwrap_or(0.0)
    }

    pub fn is_speaking(&self, user: Id) -> bool {
        self.speaking.contains(&user)
    }
    pub fn is_live(&self, user: Id, source: VideoSource) -> bool {
        self.live.contains(&relay_stream_key(user, source))
    }

    pub fn get(&self, user: Id, connection: &str) -> Option<CallParticipant> {
        self.all().into_iter().find(|participant| participant.user == user && participant.connection == *connection)
    }

    /// Everybody in this window's call, the own connection first. The pictures of a person belong to that person's
    /// first connection, because Relay names them by person.
    pub fn all(&self) -> Vec<CallParticipant> {
        let call = connection().state();
        let (Some(channel), Some(own), true) = (call.channel, call.connection, call.connected) else { return Vec::new() };
        let me = users().current_user_id();
        let relay = super::call_state::relay_call_state();
        let mut seen = Vec::new();
        let mut all = Vec::new();
        for state in voice_states().get_all_voice_states_in_channel(call.guild, channel).iter() {
            let Some(connection) = state.connection_id.cloned() else { continue };
            let user = state.user_id;
            let is_local = connection == own;
            let (camera, screen_share) = if is_local {
                (relay.camera(), relay.sharing())
            } else if seen.contains(&user) {
                (false, false)
            } else {
                seen.push(user);
                (
                    state.self_video.or(false) || self.is_live(user, VideoSource::Camera),
                    state.self_stream.or(false) || self.is_live(user, VideoSource::ScreenShare),
                )
            };
            all.push(CallParticipant {
                identity: build_voice_participant_identity(user, &connection),
                user,
                connection,
                is_local,
                muted: state.self_mute.or(false),
                camera,
                screen_share,
            });
        }
        if !all.iter().any(|participant| participant.is_local) {
            if let Some(user) = me {
                all.push(CallParticipant {
                    identity: build_voice_participant_identity(user, &own),
                    user,
                    connection: own,
                    is_local: true,
                    muted: relay.muted(),
                    camera: relay.camera(),
                    screen_share: relay.sharing(),
                });
            }
        }
        all.sort_by_key(|participant| !participant.is_local);
        all
    }
}

rx::store!(pub fn participants() -> Participants = Participants::default(););
