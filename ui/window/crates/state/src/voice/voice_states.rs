// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/engine/VoiceGatewayStateMachine.ts
// With features/voice/engine/v2/VoiceEngineV2AppVoiceStateAdapter.ts

use base::wire::{Field, GuildReady, VoiceState};
use base::{Id, Str};
use host::log::Logger;
use indexmap::IndexMap;
use rx::{batch, ObsMap};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

static LOG: Logger = Logger::new("VoiceStates");
/// `VOICE_MEDIA_GRAPH_ENTRY_LIMIT`
const ENTRY_LIMIT: usize = 4096;

/// Those in one place, the one whose state changed last at the end. `guild_id` is always there, `@me` outside communities.
pub type VoiceStates = Rc<[Rc<VoiceState>]>;

/// `normalizeVoiceMediaGraphViewerStreamKeys`: without empty ones, each once.
pub fn normalize_viewer_stream_keys(keys: &[Str]) -> Vec<Str> {
    let mut seen = HashSet::new();
    keys.iter().filter(|key| !key.is_empty() && seen.insert((*key).clone())).take(ENTRY_LIMIT).cloned().collect()
}

#[derive(Default)]
pub struct VoiceStatesStore {
    /// Everybody, in the order of the source's records. The maps below are the same by place.
    all: RefCell<IndexMap<Str, Rc<VoiceState>>>,
    connections: ObsMap<Str, Rc<VoiceState>>,
    channels: ObsMap<(Id, Id), VoiceStates>,
    /// The channels of a community with anybody in them.
    guilds: ObsMap<Id, Rc<[Id]>>,
    /// By person and community, the longest there first.
    users: ObsMap<(Id, Id), VoiceStates>,
    user_guilds: ObsMap<Id, Rc<[Id]>>,
    /// Connections that this window has left: late news about them do not count.
    ignored: RefCell<HashSet<Str>>,
}

#[derive(Default)]
struct Touched {
    connections: HashSet<Str>,
    places: HashSet<(Id, Id)>,
    people: HashSet<(Id, Id)>,
}

fn guild_of(state: &VoiceState) -> Id {
    state.guild_id.value().copied().unwrap_or(Id::ME)
}

impl VoiceStatesStore {
    fn change(&self, run: impl FnOnce(&mut IndexMap<Str, Rc<VoiceState>>, &mut Touched)) {
        let mut touched = Touched::default();
        run(&mut self.all.borrow_mut(), &mut touched);
        batch(|| self.publish(touched));
    }

    fn publish(&self, touched: Touched) {
        let all: Vec<Rc<VoiceState>> = self.all.borrow().values().cloned().collect();
        for connection in touched.connections {
            match self.all.borrow().get(&connection).cloned() {
                Some(state) => self.connections.insert(connection, state),
                None => drop(self.connections.remove(&connection)),
            }
        }
        let guilds: HashSet<Id> = touched.places.iter().map(|(guild, _)| *guild).collect();
        for (guild, channel) in touched.places {
            let there: VoiceStates =
                all.iter().filter(|state| guild_of(state) == guild && state.channel_id.value() == Some(&channel)).cloned().collect();
            put(&self.channels, (guild, channel), there);
        }
        for guild in guilds {
            let mut channels: Vec<Id> = Vec::new();
            for channel in all.iter().filter(|state| guild_of(state) == guild).filter_map(|state| state.channel_id.cloned()) {
                if !channels.contains(&channel) {
                    channels.push(channel);
                }
            }
            put(&self.guilds, guild, channels.into());
        }
        let people: HashSet<Id> = touched.people.iter().map(|(user, _)| *user).collect();
        for (user, guild) in touched.people {
            let there: VoiceStates = all.iter().filter(|state| state.user_id == user && guild_of(state) == guild).cloned().collect();
            put(&self.users, (user, guild), there);
        }
        for user in people {
            let mut guilds: Vec<Id> = Vec::new();
            for guild in all.iter().filter(|state| state.user_id == user).map(|state| guild_of(state)) {
                if !guilds.contains(&guild) {
                    guilds.push(guild);
                }
            }
            put(&self.user_guilds, user, guilds.into());
        }
    }

    pub fn handle_gateway_voice_state_update(&self, guild_id: Option<Id>, state: &VoiceState) {
        let Some(connection) = state.connection_id.value() else {
            return LOG.warn("Voice state missing connection_id");
        };
        let ignored = self.is_connection_ignored(connection);
        self.change(|all, touched| {
            if ignored {
                remove(all, connection, touched);
            } else {
                upsert(all, guild_id.unwrap_or(Id::ME), state, touched);
            }
        });
    }

    pub fn remove_voice_state_connection(&self, connection: &Str) {
        self.ignored.borrow_mut().insert(connection.clone());
        self.change(|all, touched| remove(all, connection, touched));
    }

    pub fn is_connection_ignored(&self, connection: &str) -> bool {
        self.ignored.borrow().contains(connection)
    }

    pub fn handle_gateway_ready(&self, guilds: &[GuildReady]) {
        self.change(|all, touched| {
            clear(all, touched);
            for guild in guilds {
                self.add_guild(all, guild, touched);
            }
        });
    }

    pub fn handle_guild_create(&self, guild: &GuildReady) {
        self.change(|all, touched| {
            remove_where(all, |state| guild_of(state) == guild.id, touched);
            self.add_guild(all, guild, touched);
        });
    }

    fn add_guild(&self, all: &mut IndexMap<Str, Rc<VoiceState>>, guild: &GuildReady, touched: &mut Touched) {
        for state in guild.voice_states.value().into_iter().flatten() {
            if !state.connection_id.value().is_some_and(|connection| self.is_connection_ignored(connection)) {
                upsert(all, guild.id, state, touched);
            }
        }
    }

    pub fn handle_guild_delete(&self, guild: Id) {
        self.change(|all, touched| remove_where(all, |state| guild_of(state) == guild, touched));
    }

    pub fn clear_all_voice_states(&self) {
        self.change(clear);
    }

    /// The connection asked for, or else the person's first one in that community (anywhere, without a community).
    pub fn get_current_user_voice_state(&self, guild: Option<Id>, user: Option<Id>, connection: Option<&Str>) -> Option<Rc<VoiceState>> {
        if let Some(known) = connection.and_then(|connection| self.connections.get(connection)) {
            if guild.is_none_or(|guild| guild_of(&known) == guild) {
                return Some(known);
            }
        }
        let user = user?;
        let guild = guild.or_else(|| self.user_guilds.get(&user)?.first().copied())?;
        self.users.get(&(user, guild))?.first().cloned()
    }

    /// `null` as a community is the place of private calls.
    pub fn get_voice_state(&self, guild: Option<Id>, user: Id, connection: Option<&Str>) -> Option<Rc<VoiceState>> {
        if let Some(known) = connection.and_then(|connection| self.connections.get(connection)) {
            if known.user_id == user && guild.is_none_or(|guild| guild_of(&known) == guild) {
                return Some(known);
            }
        }
        self.users.get(&(user, guild.unwrap_or(Id::ME)))?.first().cloned()
    }

    pub fn get_voice_state_by_connection_id(&self, connection: &Str) -> Option<Rc<VoiceState>> {
        self.connections.get(connection)
    }

    pub fn get_connection_voice_states(&self) -> Vec<Rc<VoiceState>> {
        // Followed through the map; the order is that of `all`.
        self.connections.with_all(|_| ());
        self.all.borrow().values().cloned().collect()
    }

    pub fn get_all_voice_states_in_channel(&self, guild: Option<Id>, channel: Id) -> VoiceStates {
        self.channels.get(&(guild.unwrap_or(Id::ME), channel)).unwrap_or_default()
    }

    /// Every channel of the community with somebody in it.
    pub fn get_all_voice_states_in_guild(&self, guild: Id) -> Vec<(Id, VoiceStates)> {
        let channels = self.guilds.get(&guild).unwrap_or_default();
        channels.iter().map(|channel| (*channel, self.get_all_voice_states_in_channel(Some(guild), *channel))).collect()
    }

    /// Every connection of a person, by community.
    pub fn get_voice_states_of_user(&self, user: Id) -> Vec<Rc<VoiceState>> {
        let guilds = self.user_guilds.get(&user).unwrap_or_default();
        guilds.iter().flat_map(|guild| self.users.get(&(user, *guild)).unwrap_or_default().to_vec()).collect()
    }
}

fn put<K: std::hash::Hash + Eq + Clone + 'static, T: PartialEq + 'static>(map: &ObsMap<K, Rc<[T]>>, key: K, there: Rc<[T]>) {
    if there.is_empty() {
        map.remove(&key);
    } else {
        map.insert(key, there);
    }
}

fn touch(state: &VoiceState, touched: &mut Touched) {
    let guild = guild_of(state);
    touched.connections.extend(state.connection_id.cloned());
    touched.places.extend(state.channel_id.value().map(|channel| (guild, *channel)));
    touched.people.insert((state.user_id, guild));
}

fn remove(all: &mut IndexMap<Str, Rc<VoiceState>>, connection: &str, touched: &mut Touched) {
    if let Some(gone) = all.shift_remove(connection) {
        touch(&gone, touched);
    }
}

fn remove_where(all: &mut IndexMap<Str, Rc<VoiceState>>, is_gone: impl Fn(&VoiceState) -> bool, touched: &mut Touched) {
    all.retain(|_, state| {
        let gone = is_gone(state);
        if gone {
            touch(state, touched);
        }
        !gone
    });
}

fn clear(all: &mut IndexMap<Str, Rc<VoiceState>>, touched: &mut Touched) {
    remove_where(all, |_| true, touched);
}

fn upsert(all: &mut IndexMap<Str, Rc<VoiceState>>, guild: Id, state: &VoiceState, touched: &mut Touched) {
    let Some(connection) = state.connection_id.value() else { return };
    remove(all, connection, touched);
    if state.channel_id.value().is_none() {
        return;
    }
    if state.session_id.value().is_some_and(|session| !session.is_empty()) {
        // The same device joined the same channel anew: its old connection is over.
        let is_stale = |known: &VoiceState| {
            known.user_id == state.user_id
                && guild_of(known) == guild
                && known.session_id.value() == state.session_id.value()
                && known.channel_id.value() == state.channel_id.value()
        };
        remove_where(all, is_stale, touched);
    }
    let keys = normalize_viewer_stream_keys(state.viewer_stream_keys.value().map_or(&[], Vec::as_slice));
    let state = Rc::new(VoiceState { guild_id: Field::Is(guild), viewer_stream_keys: Field::Is(keys), ..state.clone() });
    touch(&state, touched);
    all.insert(connection.clone(), state);
}

rx::store!(pub fn voice_states() -> VoiceStatesStore = VoiceStatesStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    fn state(text: &str) -> VoiceState {
        serde_json::from_str(text).unwrap()
    }
    fn who(there: &VoiceStates) -> Vec<u64> {
        there.iter().map(|state| state.user_id.0).collect()
    }

    #[test]
    fn joins_moves_and_leaves() {
        let store = VoiceStatesStore::default();
        let guild = Some(Id(1));
        store.handle_gateway_voice_state_update(guild, &state(r#"{"user_id":"5","channel_id":"10","connection_id":"a","session_id":"s"}"#));
        store.handle_gateway_voice_state_update(guild, &state(r#"{"user_id":"6","channel_id":"10","connection_id":"b"}"#));
        assert_eq!(who(&store.get_all_voice_states_in_channel(guild, Id(10))), [5, 6]);
        // The same device comes back with another connection.
        store.handle_gateway_voice_state_update(guild, &state(r#"{"user_id":"5","channel_id":"10","connection_id":"c","session_id":"s"}"#));
        assert_eq!(who(&store.get_all_voice_states_in_channel(guild, Id(10))), [6, 5]);
        assert!(store.get_voice_state_by_connection_id(&"a".into()).is_none());
        store.handle_gateway_voice_state_update(guild, &state(r#"{"user_id":"6","channel_id":"11","connection_id":"b"}"#));
        assert_eq!(store.get_all_voice_states_in_guild(Id(1)).len(), 2);
        store.handle_gateway_voice_state_update(guild, &state(r#"{"user_id":"6","channel_id":null,"connection_id":"b"}"#));
        assert_eq!(store.get_all_voice_states_in_guild(Id(1)).len(), 1);
        assert_eq!(store.get_current_user_voice_state(None, Some(Id(5)), None).unwrap().connection_id.cloned().as_deref(), Some("c"));
        // One's own connection that was left does not come back.
        store.remove_voice_state_connection(&"c".into());
        store.handle_gateway_voice_state_update(guild, &state(r#"{"user_id":"5","channel_id":"10","connection_id":"c"}"#));
        assert!(store.get_all_voice_states_in_guild(Id(1)).is_empty() && store.get_connection_voice_states().is_empty());
    }

    #[test]
    fn a_private_call_is_at_home() {
        let store = VoiceStatesStore::default();
        store.handle_gateway_voice_state_update(None, &state(r#"{"user_id":"5","channel_id":"10","connection_id":"a","viewer_stream_keys":["x","","x"]}"#));
        let known = store.get_voice_state(None, Id(5), None).unwrap();
        assert_eq!((known.guild_id.cloned(), known.viewer_stream_keys.value().unwrap().len()), (Some(Id::ME), 1));
        store.handle_guild_delete(Id(1));
        assert_eq!(who(&store.get_all_voice_states_in_channel(None, Id(10))), [5]);
    }
}
