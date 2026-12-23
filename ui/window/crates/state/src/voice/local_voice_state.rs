// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/LocalVoiceState.ts and LocalVoiceStateMachine.ts

use crate::voice::voice_states::normalize_viewer_stream_keys;
use base::Str;
use rx::{batch, reaction, untracked, Obs, ObsMap};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocalVoiceConnectionState {
    pub self_mute: bool,
    pub self_deaf: bool,
    pub self_video: bool,
    pub self_stream: bool,
    pub viewer_stream_keys: Vec<Str>,
    pub has_user_set_mute: bool,
    pub has_user_set_deaf: bool,
    pub should_unmute_on_undeafen: bool,
}

/// What is said about a connection; `None` leaves it as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocalVoiceStateSeed {
    pub self_mute: Option<bool>,
    pub self_deaf: Option<bool>,
    pub self_video: Option<bool>,
    pub self_stream: Option<bool>,
    pub viewer_stream_keys: Option<Vec<Str>>,
    pub has_user_set_mute: Option<bool>,
    pub has_user_set_deaf: Option<bool>,
    pub should_unmute_on_undeafen: Option<bool>,
}

/// One's own microphone, speaker, camera and screen as wished here, for the call one is in and for the next one.
#[derive(Default)]
pub struct LocalVoiceStateStore {
    fallback: Obs<LocalVoiceConnectionState>,
    connections: ObsMap<Str, LocalVoiceConnectionState>,
    /// The connection of the call one is in; `area-calls` says so.
    active: Obs<Option<Str>>,
    persisted_self_mute: Obs<bool>,
    persisted_self_deaf: Obs<bool>,
    persisted_has_user_set_mute: Obs<bool>,
    persisted_has_user_set_deaf: Obs<bool>,
}

impl LocalVoiceStateStore {
    pub fn set_active_connection_id(&self, connection: Option<Str>) {
        self.active.set(connection);
    }

    fn read<R>(&self, get: impl Fn(&LocalVoiceConnectionState) -> R) -> R {
        let active = self.active.get().and_then(|connection| self.connections.with(&connection, |state| state.map(&get)));
        active.unwrap_or_else(|| self.fallback.with(get))
    }

    pub fn get_self_mute(&self) -> bool {
        self.read(|state| state.self_mute)
    }
    pub fn get_self_deaf(&self) -> bool {
        self.read(|state| state.self_deaf)
    }
    pub fn get_self_video(&self) -> bool {
        self.read(|state| state.self_video)
    }
    pub fn get_self_stream(&self) -> bool {
        self.read(|state| state.self_stream)
    }
    pub fn get_viewer_stream_keys(&self) -> Vec<Str> {
        self.read(|state| state.viewer_stream_keys.clone())
    }

    fn create_from_context(&self, seed: &LocalVoiceStateSeed) -> LocalVoiceConnectionState {
        let fallback = self.fallback.get_untracked();
        LocalVoiceConnectionState {
            self_mute: seed.self_mute.unwrap_or(self.persisted_self_mute.get_untracked()),
            self_deaf: seed.self_deaf.unwrap_or(self.persisted_self_deaf.get_untracked()),
            self_video: seed.self_video.unwrap_or(fallback.self_video),
            self_stream: seed.self_stream.unwrap_or(fallback.self_stream),
            viewer_stream_keys: normalize_viewer_stream_keys(seed.viewer_stream_keys.as_ref().unwrap_or(&fallback.viewer_stream_keys)),
            has_user_set_mute: seed.has_user_set_mute.unwrap_or(self.persisted_has_user_set_mute.get_untracked()),
            has_user_set_deaf: seed.has_user_set_deaf.unwrap_or(self.persisted_has_user_set_deaf.get_untracked()),
            should_unmute_on_undeafen: seed.should_unmute_on_undeafen.unwrap_or(fallback.should_unmute_on_undeafen),
        }
    }

    fn known(&self, connection: &Str) -> Option<LocalVoiceConnectionState> {
        untracked(|| self.connections.get(connection))
    }

    fn update_active(&self, update: impl FnOnce(&mut LocalVoiceConnectionState)) -> LocalVoiceConnectionState {
        let Some(active) = self.active.get_untracked() else {
            let mut state = self.fallback.get_untracked();
            update(&mut state);
            self.fallback.set(state.clone());
            return state;
        };
        let mut state = self.known(&active).unwrap_or_else(|| self.create_from_context(&LocalVoiceStateSeed::default()));
        update(&mut state);
        self.connections.insert(active, state.clone());
        state
    }

    fn persist_audio(&self, state: &LocalVoiceConnectionState) {
        let mut fallback = self.fallback.get_untracked();
        fallback.self_mute = state.self_mute;
        fallback.self_deaf = state.self_deaf;
        fallback.has_user_set_mute = state.has_user_set_mute;
        fallback.has_user_set_deaf = state.has_user_set_deaf;
        fallback.should_unmute_on_undeafen = state.should_unmute_on_undeafen;
        self.fallback.set(fallback);
        self.persisted_self_mute.set(state.self_mute);
        self.persisted_self_deaf.set(state.self_deaf);
        self.persisted_has_user_set_mute.set(state.has_user_set_mute);
        self.persisted_has_user_set_deaf.set(state.has_user_set_deaf);
    }

    fn update_audio(&self, update: impl FnOnce(&mut LocalVoiceConnectionState)) {
        batch(|| {
            let state = self.update_active(update);
            self.persist_audio(&state);
        });
    }

    pub fn toggle_self_mute(&self) {
        self.update_audio(|state| {
            let muted = !state.self_mute;
            state.has_user_set_mute = true;
            if state.self_deaf && !muted {
                state.self_deaf = false;
                state.has_user_set_deaf = true;
            }
            state.self_mute = muted;
            state.should_unmute_on_undeafen &= state.self_deaf;
        });
    }

    pub fn toggle_self_deaf(&self) {
        self.update_audio(|state| {
            state.has_user_set_deaf = true;
            if state.self_deaf {
                state.self_deaf = false;
                state.self_mute &= !state.should_unmute_on_undeafen;
                state.should_unmute_on_undeafen = false;
            } else {
                state.should_unmute_on_undeafen = !state.self_mute;
                state.self_deaf = true;
                state.self_mute = true;
            }
        });
    }

    pub fn update_self_mute(&self, muted: bool) {
        self.update_audio(|state| state.self_mute = muted);
    }

    pub fn update_self_deaf(&self, deafened: bool) {
        self.update_audio(|state| {
            state.self_deaf = deafened;
            state.should_unmute_on_undeafen &= deafened;
        });
    }

    pub fn update_self_video(&self, video: bool) {
        batch(|| drop(self.update_active(|state| state.self_video = video)));
    }

    pub fn update_self_stream(&self, streaming: bool) {
        batch(|| drop(self.update_active(|state| state.self_stream = streaming)));
    }

    pub fn update_viewer_stream_keys(&self, keys: &[Str]) {
        batch(|| drop(self.update_active(|state| state.viewer_stream_keys = normalize_viewer_stream_keys(keys))));
    }

    /// The state a connection begins with; nothing if it has one.
    pub fn seed_connection_state(&self, connection: &Str, seed: &LocalVoiceStateSeed) {
        if self.known(connection).is_some() {
            return;
        }
        batch(|| {
            let state = self.create_from_context(seed);
            self.connections.insert(connection.clone(), state.clone());
            self.persist_audio(&state);
        });
    }

    pub fn sync_connection_state(&self, connection: &Str, seed: &LocalVoiceStateSeed) {
        batch(|| {
            let mut state = self.known(connection).unwrap_or_else(|| self.create_from_context(seed));
            state.self_mute = seed.self_mute.unwrap_or(state.self_mute);
            state.self_deaf = seed.self_deaf.unwrap_or(state.self_deaf);
            state.self_video = seed.self_video.unwrap_or(state.self_video);
            state.self_stream = seed.self_stream.unwrap_or(state.self_stream);
            if let Some(keys) = &seed.viewer_stream_keys {
                state.viewer_stream_keys = normalize_viewer_stream_keys(keys);
            }
            state.has_user_set_mute = seed.has_user_set_mute.unwrap_or(state.has_user_set_mute);
            state.has_user_set_deaf = seed.has_user_set_deaf.unwrap_or(state.has_user_set_deaf);
            state.should_unmute_on_undeafen = seed.should_unmute_on_undeafen.unwrap_or(state.should_unmute_on_undeafen);
            self.connections.insert(connection.clone(), state.clone());
            self.persist_audio(&state);
        });
    }

    pub fn clear_connection_state(&self, connection: Option<&Str>) {
        let Some(connection) = connection.filter(|connection| !connection.is_empty()) else { return };
        batch(|| {
            self.connections.remove(connection);
            let mut fallback = self.fallback.get_untracked();
            fallback.self_video = false;
            fallback.self_stream = false;
            fallback.viewer_stream_keys.clear();
            self.fallback.set(fallback);
        });
    }

    /// What is kept between two starts, or was changed in another window, holds until a call has its own.
    fn apply_persisted_defaults(&self) {
        if self.active.get_untracked().is_some() {
            return;
        }
        let mut fallback = self.fallback.get_untracked();
        fallback.self_mute = self.persisted_self_mute.get_untracked();
        fallback.self_deaf = self.persisted_self_deaf.get_untracked();
        fallback.has_user_set_mute = self.persisted_has_user_set_mute.get_untracked();
        fallback.has_user_set_deaf = self.persisted_has_user_set_deaf.get_untracked();
        fallback.should_unmute_on_undeafen &= fallback.self_deaf;
        self.fallback.set(fallback);
    }
}

pub fn start() {
    let store = local_voice_state();
    host::storage::persist("LocalVoiceState")
        .field("persistedSelfMute", &store.persisted_self_mute)
        .field("persistedSelfDeaf", &store.persisted_self_deaf)
        .field("persistedHasUserSetMute", &store.persisted_has_user_set_mute)
        .field("persistedHasUserSetDeaf", &store.persisted_has_user_set_deaf)
        .sync_across_tabs()
        .start();
    store.apply_persisted_defaults();
    reaction(
        move || {
            let set = (store.persisted_has_user_set_mute.get(), store.persisted_has_user_set_deaf.get());
            (store.active.get(), store.persisted_self_mute.get(), store.persisted_self_deaf.get(), set)
        },
        move |_, _| store.apply_persisted_defaults(),
    )
    .forever();
}

rx::store!(pub fn local_voice_state() -> LocalVoiceStateStore = LocalVoiceStateStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(store: &LocalVoiceStateStore) -> (bool, bool) {
        (store.get_self_mute(), store.get_self_deaf())
    }

    #[test]
    fn mute_and_deafen_go_together() {
        let store = LocalVoiceStateStore::default();
        store.toggle_self_deaf();
        assert_eq!(heard(&store), (true, true));
        store.toggle_self_deaf();
        assert_eq!(heard(&store), (false, false), "the microphone was on before");
        store.toggle_self_mute();
        store.toggle_self_deaf();
        store.toggle_self_deaf();
        assert_eq!(heard(&store), (true, false), "it was off before");
        store.toggle_self_deaf();
        store.toggle_self_mute();
        assert_eq!(heard(&store), (false, false), "switching the microphone on ends both");
    }

    #[test]
    fn a_call_has_its_own_state_and_leaves_the_sound_behind() {
        let store = LocalVoiceStateStore::default();
        store.seed_connection_state(&"a".into(), &LocalVoiceStateSeed { self_mute: Some(true), ..Default::default() });
        store.set_active_connection_id(Some("a".into()));
        store.update_self_video(true);
        store.update_viewer_stream_keys(&["k".into(), "k".into()]);
        assert_eq!((store.get_self_mute(), store.get_self_video(), store.get_viewer_stream_keys().len()), (true, true, 1));
        store.set_active_connection_id(None);
        store.clear_connection_state(Some(&"a".into()));
        assert_eq!((store.get_self_mute(), store.get_self_video(), store.get_viewer_stream_keys().len()), (true, false, 0));
    }
}
