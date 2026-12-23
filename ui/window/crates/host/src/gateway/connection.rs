// STUB until the real one lands from the connection thread.
use base::{Id, Str};
use rx::Obs;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Connection {
    pub connected: Obs<bool>,
    pub connecting: Obs<bool>,
    pub ready: Obs<bool>,
    pub interrupted: Obs<bool>,
    pub session_id: Obs<Option<Str>>,
    pub epoch: Obs<u32>,
}
rx::store!(pub fn connection() -> Connection = Connection::default(););

/// What to be told about a community (`op 14`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct GuildSubscription {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typing: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<Id>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member_list_channels: Option<BTreeMap<Id, Vec<(u32, u32)>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member_list_ops: Option<u32>,
    // STUB: the two for threads, wanted by `ThreadSubscriptions`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threads: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread_member_lists: Option<Vec<Id>>,
}
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct MembersRequest {
    pub guild_id: Id,
    /// Instead of `guild_id`, to ask several at once.
    pub guild_ids: Option<Vec<Id>>,
    pub query: Option<Str>,
    pub limit: Option<u32>,
    pub user_ids: Option<Vec<Id>>,
    pub presences: Option<bool>,
    pub nonce: Option<Str>,
}
impl Connection {
    pub fn request_guild_members(&self, _request: MembersRequest) {}
    pub fn update_subscriptions(&self, _guilds: BTreeMap<Id, GuildSubscription>) {}
    pub fn update_presence(&self, _presence: &base::wire::Presence) {}
    pub fn request_guild_counts(&self, _guilds: &[Id]) {}
    pub fn request_channel_member_counts(&self, _channels: &[(Id, Id)]) {}
    pub fn request_forum_unreads(&self, _guild: Id, _channel: Id, _threads: &[(Id, Id)]) {}
    pub fn sync_guild(&self, _guild: Id) {}
    // STUB: `hasCompletedGuildSync`
    pub fn has_completed_guild_sync(&self, _guild: Id) -> bool {
        false
    }
}
