// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/events/EventRouter.ts and the handlers it names

//! What the server tells while the window is open.

use base::wire::*;
use base::Id;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use std::rc::Rc;
use view::Str;

macro_rules! events {
    ($($(#[$doc:meta])* $name:ident($payload:ty) = $wire:literal,)*) => {
        /// One message of the live connection. Large payloads are shared, so stores can keep them.
        #[derive(Clone, Debug)]
        pub enum Event {
            $($(#[$doc])* $name(Rc<$payload>),)*
            /// Nothing here knows this name.
            Unknown(String, serde_json::Value),
        }
        impl Event {
            pub fn read(name: &str, payload: &str) -> serde_json::Result<Event> {
                Ok(match name {
                    $($wire => Event::$name(Rc::new(serde_json::from_str(payload)?)),)*
                    _ => Event::Unknown(name.into(), serde_json::from_str(payload)?),
                })
            }
            /// As it is called on the wire.
            pub fn name(&self) -> &str {
                match self {
                    $(Event::$name(_) => $wire,)*
                    Event::Unknown(name, _) => name,
                }
            }
        }
    };
}

events! {
    Ready(Ready) = "READY",
    AuthSessionChange(AuthSessionChange) = "AUTH_SESSION_CHANGE",
    UserUpdate(User) = "USER_UPDATE",
    UserSettingsUpdate(UserSettings) = "USER_SETTINGS_UPDATE",
    UserGuildSettingsUpdate(UserGuildSettings) = "USER_GUILD_SETTINGS_UPDATE",
    UserPinnedDmsUpdate(Vec<Id>) = "USER_PINNED_DMS_UPDATE",
    UserNoteUpdate(UserNote) = "USER_NOTE_UPDATE",
    UserConnectionsUpdate(UserConnections) = "USER_CONNECTIONS_UPDATE",
    WebAuthnCredentialsUpdate(Vec<WebAuthnCredential>) = "WEBAUTHN_CREDENTIALS_UPDATE",
    GuildCreate(GuildReady) = "GUILD_CREATE",
    GuildUpdate(Guild) = "GUILD_UPDATE",
    GuildDelete(GuildDelete) = "GUILD_DELETE",
    GuildBanAdd(GuildUser) = "GUILD_BAN_ADD",
    GuildBanRemove(GuildUser) = "GUILD_BAN_REMOVE",
    GuildEmojisUpdate(GuildEmojis) = "GUILD_EMOJIS_UPDATE",
    GuildStickersUpdate(GuildStickers) = "GUILD_STICKERS_UPDATE",
    /// The answer to `sync` in a subscription: the whole community again.
    GuildSync(GuildReady) = "GUILD_SYNC",
    GuildMemberAdd(GuildMember) = "GUILD_MEMBER_ADD",
    GuildMemberUpdate(GuildMember) = "GUILD_MEMBER_UPDATE",
    GuildMemberRemove(GuildUser) = "GUILD_MEMBER_REMOVE",
    GuildMembersChunk(GuildMembersChunk) = "GUILD_MEMBERS_CHUNK",
    GuildMemberListUpdate(MemberListUpdate) = "GUILD_MEMBER_LIST_UPDATE",
    GuildCountsUpdate(GuildCounts) = "GUILD_COUNTS_UPDATE",
    GuildHealthUpdate(GuildHealth) = "GUILD_HEALTH_UPDATE",
    ChannelMemberCountsUpdate(ChannelMemberCounts) = "CHANNEL_MEMBER_COUNTS_UPDATE",
    GuildRoleCreate(GuildRole) = "GUILD_ROLE_CREATE",
    GuildRoleUpdate(GuildRole) = "GUILD_ROLE_UPDATE",
    GuildRoleDelete(GuildRoleDelete) = "GUILD_ROLE_DELETE",
    GuildRoleUpdateBulk(GuildRoles) = "GUILD_ROLE_UPDATE_BULK",
    ChannelCreate(Channel) = "CHANNEL_CREATE",
    ChannelUpdate(Channel) = "CHANNEL_UPDATE",
    ChannelUpdateBulk(Channels) = "CHANNEL_UPDATE_BULK",
    ChannelDelete(Channel) = "CHANNEL_DELETE",
    ThreadCreate(Channel) = "THREAD_CREATE",
    ThreadUpdate(Channel) = "THREAD_UPDATE",
    ThreadDelete(ThreadDelete) = "THREAD_DELETE",
    ThreadListSync(ThreadListSync) = "THREAD_LIST_SYNC",
    ThreadMemberUpdate(GuildThreadMember) = "THREAD_MEMBER_UPDATE",
    ThreadMembersUpdate(ThreadMembersUpdate) = "THREAD_MEMBERS_UPDATE",
    ThreadMemberListUpdate(ThreadMemberList) = "THREAD_MEMBER_LIST_UPDATE",
    ForumUnreads(ForumUnreads) = "FORUM_UNREADS",
    PassiveUpdates(PassiveUpdates) = "PASSIVE_UPDATES",
    ChannelPinsUpdate(ChannelPins) = "CHANNEL_PINS_UPDATE",
    ChannelPinsAck(ChannelPinsAck) = "CHANNEL_PINS_ACK",
    ChannelRecipientAdd(ChannelRecipient) = "CHANNEL_RECIPIENT_ADD",
    ChannelRecipientRemove(ChannelRecipient) = "CHANNEL_RECIPIENT_REMOVE",
    MessageCreate(Message) = "MESSAGE_CREATE",
    MessageUpdate(Message) = "MESSAGE_UPDATE",
    MessageDelete(MessageDelete) = "MESSAGE_DELETE",
    MessageDeleteBulk(MessageDeleteBulk) = "MESSAGE_DELETE_BULK",
    MessageAck(MessageAck) = "MESSAGE_ACK",
    MessagePollVoteAdd(PollVotes) = "MESSAGE_POLL_VOTE_ADD",
    MessagePollVoteRemove(PollVotes) = "MESSAGE_POLL_VOTE_REMOVE",
    MessagePollVoteAddMany(PollVotes) = "MESSAGE_POLL_VOTE_ADD_MANY",
    MessagePollVoteRemoveMany(PollVotes) = "MESSAGE_POLL_VOTE_REMOVE_MANY",
    MessagePollOwnVotesUpdate(PollOwnVotes) = "MESSAGE_POLL_OWN_VOTES_UPDATE",
    MessageReactionAdd(MessageReaction) = "MESSAGE_REACTION_ADD",
    MessageReactionAddMany(MessageReactions) = "MESSAGE_REACTION_ADD_MANY",
    MessageReactionRemove(MessageReaction) = "MESSAGE_REACTION_REMOVE",
    MessageReactionRemoveAll(MessagePlace) = "MESSAGE_REACTION_REMOVE_ALL",
    MessageReactionRemoveEmoji(MessageReactionEmoji) = "MESSAGE_REACTION_REMOVE_EMOJI",
    TypingStart(TypingStart) = "TYPING_START",
    RecentMentionDelete(MessageId) = "RECENT_MENTION_DELETE",
    SavedMessageCreate(Message) = "SAVED_MESSAGE_CREATE",
    SavedMessageDelete(MessageId) = "SAVED_MESSAGE_DELETE",
    PresenceUpdate(Presence) = "PRESENCE_UPDATE",
    VoiceStateUpdate(VoiceState) = "VOICE_STATE_UPDATE",
    VoiceServerUpdate(VoiceServer) = "VOICE_SERVER_UPDATE",
    VoiceSignal(VoiceSignal) = "VOICE_SIGNAL",
    CallCreate(Call) = "CALL_CREATE",
    CallUpdate(Call) = "CALL_UPDATE",
    CallDelete(Call) = "CALL_DELETE",
    StageInstanceCreate(StageInstance) = "STAGE_INSTANCE_CREATE",
    StageInstanceUpdate(StageInstance) = "STAGE_INSTANCE_UPDATE",
    StageInstanceDelete(StageInstance) = "STAGE_INSTANCE_DELETE",
    StageCountsUpdate(StageCounts) = "STAGE_COUNTS_UPDATE",
    StageAudienceListUpdate(StageAudienceList) = "STAGE_AUDIENCE_LIST_UPDATE",
    StageVoiceStatesSync(StageVoiceStates) = "STAGE_VOICE_STATES_SYNC",
    VoiceJoinQueued(VoiceJoinQueued) = "VOICE_JOIN_QUEUED",
    EntranceSoundPlay(EntranceSound) = "ENTRANCE_SOUND_PLAY",
    InviteCreate(Invite) = "INVITE_CREATE",
    InviteDelete(InviteDelete) = "INVITE_DELETE",
    RelationshipAdd(Relationship) = "RELATIONSHIP_ADD",
    RelationshipUpdate(Relationship) = "RELATIONSHIP_UPDATE",
    RelationshipRemove(Relationship) = "RELATIONSHIP_REMOVE",
    WebhooksUpdate(WebhooksUpdate) = "WEBHOOKS_UPDATE",
    FavoriteMemeCreate(FavoriteMeme) = "FAVORITE_MEME_CREATE",
    FavoriteMemeUpdate(FavoriteMeme) = "FAVORITE_MEME_UPDATE",
    FavoriteMemeDelete(FavoriteMeme) = "FAVORITE_MEME_DELETE",
}

macro_rules! payloads {
    ($($(#[$meta:meta])* $name:ident { $($(#[$inner:meta])* $key:ident: $ty:ty,)* })*) => {$(
        $(#[$meta])*
        #[derive(Clone, Debug, Deserialize)]
        pub struct $name { $($(#[$inner])* pub $key: $ty,)* }
    )*};
}

payloads! {
    /// Everything the window starts from.
    Ready {
        session_id: Str,
        user: User,
        guilds: Vec<GuildReady>,
        #[serde(default)] private_channels: Field<Vec<Channel>>,
        #[serde(default)] notes: Field<BTreeMap<Id, Str>>,
        #[serde(default)] country_code: Field<Str>,
        #[serde(default)] latitude: Field<Str>,
        #[serde(default)] longitude: Field<Str>,
        #[serde(default)] pinned_dms: Field<Vec<Id>>,
        #[serde(default)] relationships: Field<Vec<Relationship>>,
        #[serde(default)] favorite_memes: Field<Vec<FavoriteMeme>>,
        #[serde(default)] users: Field<Vec<User>>,
        #[serde(default)] user_settings: Field<UserSettings>,
        #[serde(default)] user_guild_settings: Field<Vec<UserGuildSettings>>,
        #[serde(default)] read_states: Field<Vec<ReadState>>,
        #[serde(default)] presences: Field<Vec<Presence>>,
        #[serde(default)] auth_session_id_hash: Field<Str>,
        #[serde(default)] rtc_regions: Field<Vec<RtcRegion>>,
        #[serde(default)] webauthn_credentials: Field<Vec<WebAuthnCredential>>,
        #[serde(default)] stage_channels: Field<bool>,
        #[serde(default)] stage_channels_everyone: Field<bool>,
    }
    AuthSessionChange {
        #[serde(default)] new_token: Field<Str>,
        #[serde(default)] new_auth_session_id_hash: Field<Str>,
    }
    UserNote {
        id: Id,
        #[serde(default)] note: Field<Str>,
    }
    UserConnections { connections: Vec<Connection>, }
    GuildDelete {
        id: Id,
        #[serde(default)] unavailable: bool,
        #[serde(default)] unavailable_hidden: bool,
    }
    GuildUser { guild_id: Id, user: User, }
    GuildEmojis { guild_id: Id, emojis: Vec<Emoji>, }
    GuildStickers { guild_id: Id, stickers: Vec<Sticker>, }
    GuildMember {
        guild_id: Id,
        #[serde(flatten)] member: Member,
    }
    GuildMembersChunk {
        guild_id: Id,
        members: Vec<Member>,
        #[serde(default)] chunk_index: u32,
        #[serde(default = "one")] chunk_count: u32,
        #[serde(default)] not_found: Vec<Str>,
        #[serde(default)] presences: Vec<Presence>,
        #[serde(default)] nonce: Field<Str>,
    }
    #[derive(serde::Serialize)]
    MemberListGroup { id: Str, count: u32, }
    /// A row of the member list: a heading or a person. Neither is a row the server does not tell.
    #[derive(Default, PartialEq, serde::Serialize)]
    MemberListItem {
        #[serde(default)] member: Field<Member>,
        #[serde(default)] group: Field<MemberListGroup>,
    }
    /// `SYNC` has a range and items, `INSERT` and `UPDATE` an index and an item, `DELETE` an index, `INVALIDATE` a range.
    MemberListOp {
        #[serde(default)] op: Str,
        #[serde(default)] range: Option<(u32, u32)>,
        #[serde(default)] items: Vec<Option<MemberListItem>>,
        #[serde(default)] index: Option<u32>,
        #[serde(default)] item: Option<MemberListItem>,
    }
    MemberListUpdate {
        #[serde(default)] guild_id: Field<Id>,
        /// The list: `everyone` or the id of a channel with rules of its own.
        #[serde(default)] id: Str,
        #[serde(default)] channel_id: Field<Id>,
        #[serde(default)] member_count: u32,
        #[serde(default)] online_count: u32,
        #[serde(default)] groups: Vec<MemberListGroup>,
        #[serde(default)] ops: Vec<MemberListOp>,
        /// There in the ordered protocol; its values are checked by the member list.
        #[serde(default)] version: Field<u64>,
        #[serde(default)] ranges: Option<Vec<(u32, u32)>>,
        #[serde(default)] base: Field<u64>,
        #[serde(default)] steps: Option<Vec<u32>>,
        #[serde(default)] digest: Field<u64>,
    }
    GuildCount { guild_id: Id, member_count: u32, online_count: u32, }
    GuildCounts { #[serde(default)] counts: Vec<GuildCount>, }
    ChannelMemberCount { guild_id: Id, channel_id: Id, member_count: u32, online_count: u32, }
    ChannelMemberCounts { #[serde(default)] counts: Vec<ChannelMemberCount>, }
    GuildHealth { guild_id: Id, #[serde(default)] degraded: bool, }
    GuildRole { guild_id: Id, role: Role, }
    GuildRoleDelete { guild_id: Id, role_id: Id, }
    GuildRoles { guild_id: Id, roles: Vec<Role>, }
    Channels { channels: Vec<Channel>, }
    ThreadDelete {
        id: Id,
        guild_id: Id,
        #[serde(default)] parent_id: Field<Id>,
        #[serde(rename = "type", default)] r#type: u32,
    }
    ThreadListSync {
        guild_id: Id,
        #[serde(default)] channel_ids: Field<Vec<Id>>,
        #[serde(default)] threads: Vec<Channel>,
        #[serde(default)] members: Vec<ThreadMember>,
    }
    GuildThreadMember {
        guild_id: Id,
        #[serde(flatten)] member: ThreadMember,
    }
    ThreadMembersUpdate {
        id: Id,
        guild_id: Id,
        member_count: u32,
        #[serde(default)] added_members: Vec<ThreadMember>,
        #[serde(default)] removed_member_ids: Vec<Id>,
    }
    ThreadMemberListRow {
        user_id: Id,
        #[serde(default)] join_timestamp: Field<When>,
        #[serde(default)] flags: u32,
        #[serde(default)] member: Field<Member>,
        #[serde(default)] presence: Field<Presence>,
    }
    ThreadMemberList { guild_id: Id, thread_id: Id, members: Vec<ThreadMemberListRow>, }
    ForumUnread {
        thread_id: Id,
        #[serde(default)] count: Field<u32>,
        #[serde(default)] missing: bool,
    }
    ForumUnreads { guild_id: Id, channel_id: Id, threads: Vec<ForumUnread>, }
    /// What happened in a community that is not looked at.
    PassiveUpdates {
        guild_id: Id,
        /// The newest message of each channel.
        #[serde(default)] channels: BTreeMap<Id, Id>,
        #[serde(default)] voice_states: Field<Vec<VoiceState>>,
        #[serde(default)] stage_counts: Field<Vec<StageCounts>>,
    }
    ChannelPins { channel_id: Id, #[serde(default)] last_pin_timestamp: Field<When>, }
    ChannelPinsAck { channel_id: Id, #[serde(default)] timestamp: Field<When>, }
    ChannelRecipient { channel_id: Id, user: User, }
    MessageDelete { id: Id, channel_id: Id, }
    MessageDeleteBulk { channel_id: Id, ids: Vec<Id>, }
    MessageAck {
        channel_id: Id,
        message_id: Id,
        #[serde(default)] mention_count: u32,
        #[serde(default)] manual: bool,
        #[serde(default)] version: Field<Str>,
    }
    MessageId { message_id: Id, }
    MessagePlace { channel_id: Id, message_id: Id, }
    PollVote { #[serde(default)] user_id: Field<Id>, answer_id: u32, }
    PollOwnVotes {
        channel_id: Id,
        message_id: Id,
        #[serde(default)] guild_id: Field<Id>,
        answer_ids: Vec<u32>,
    }
    MessageReaction {
        user_id: Id,
        channel_id: Id,
        message_id: Id,
        emoji: ReactionEmoji,
        #[serde(default)] guild_id: Field<Id>,
        #[serde(default)] member: Field<Member>,
    }
    ReactionOf { user_id: Id, emoji: ReactionEmoji, #[serde(default)] member: Field<Member>, }
    MessageReactions {
        channel_id: Id,
        message_id: Id,
        #[serde(default)] guild_id: Field<Id>,
        reactions: Vec<ReactionOf>,
    }
    MessageReactionEmoji { channel_id: Id, message_id: Id, emoji: ReactionEmoji, }
    TypingStart {
        channel_id: Id,
        user_id: Id,
        #[serde(default)] timestamp: f64,
        #[serde(default)] guild_id: Field<Id>,
        #[serde(default)] member: Field<Member>,
    }
    /// Where a call runs. In Relay `relay` is true and the media never touches the page.
    VoiceServer {
        #[serde(default)] relay: bool,
        #[serde(default)] p2p: bool,
        #[serde(default)] token: Field<Str>,
        #[serde(default)] endpoint: Field<Str>,
        connection_id: Str,
        #[serde(default)] guild_id: Field<Id>,
        #[serde(default)] channel_id: Field<Id>,
        #[serde(default)] e2ee_key: Field<Str>,
        #[serde(default)] room: Field<Str>,
        #[serde(default)] ice_servers: Field<serde_json::Value>,
    }
    VoiceSignal {
        #[serde(default)] guild_id: Field<Id>,
        channel_id: Id,
        from: Str,
        user_id: Id,
        #[serde(default)] data: serde_json::Value,
    }
    StageAudienceOp { op: Str, range: (u32, u32), items: Vec<StageAudienceRow>, }
    StageAudienceList { guild_id: Id, channel_id: Id, count: u32, ops: Vec<StageAudienceOp>, }
    StageVoiceStates { guild_id: Id, channel_id: Id, voice_states: Vec<VoiceState>, }
    VoiceJoinQueued { guild_id: Id, channel_id: Id, retry_after_ms: f64, }
    EntranceSound {
        user_id: Id,
        channel_id: Id,
        #[serde(default)] guild_id: Field<Id>,
        sound_id: Str,
        hash: Str,
        url: Str,
        duration_ms: f64,
        content_type: Str,
    }
    InviteDelete { code: Str, #[serde(default)] guild_id: Field<Id>, }
    WebhooksUpdate { channel_id: Id, guild_id: Id, }
}

/// Kept for the next start of the window. Absent fields are not written.
impl serde::Serialize for Ready {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = to.serialize_map(None)?;
        map.serialize_entry("session_id", &self.session_id)?;
        map.serialize_entry("user", &self.user)?;
        map.serialize_entry("guilds", &self.guilds)?;
        macro_rules! fields {
            ($($key:ident)*) => {$(
                if self.$key.is_present() {
                    map.serialize_entry(stringify!($key), &self.$key)?;
                }
            )*};
        }
        fields! {
            private_channels notes country_code latitude longitude pinned_dms relationships favorite_memes users
            user_settings user_guild_settings read_states presences auth_session_id_hash rtc_regions
            webauthn_credentials stage_channels stage_channels_everyone
        }
        map.end()
    }
}

impl PartialEq for MemberListGroup {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.count == other.count
    }
}

fn one() -> u32 {
    1
}

/// `MESSAGE_POLL_VOTE_ADD` names one vote, `..._MANY` a list; here it is always a list.
#[derive(Clone, Debug)]
pub struct PollVotes {
    pub channel_id: Id,
    pub message_id: Id,
    pub guild_id: Field<Id>,
    pub votes: Vec<PollVote>,
}
impl<'de> Deserialize<'de> for PollVotes {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Wire {
            channel_id: Id,
            message_id: Id,
            #[serde(default)]
            guild_id: Field<Id>,
            #[serde(default)]
            votes: Vec<PollVote>,
            #[serde(default)]
            user_id: Field<Id>,
            answer_id: Option<u32>,
        }
        let Wire { channel_id, message_id, guild_id, mut votes, user_id, answer_id } = Wire::deserialize(from)?;
        votes.extend(answer_id.map(|answer_id| PollVote { user_id, answer_id }));
        Ok(Self { channel_id, message_id, guild_id, votes })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_events() {
        let Event::GuildMemberAdd(added) = Event::read("GUILD_MEMBER_ADD", r#"{"guild_id":"5","user":{"id":"1","username":"a"},"roles":["7"],"joined_at":"2026-12-01T10:00:00Z"}"#).unwrap() else { panic!() };
        assert_eq!((added.guild_id, added.member.user.value().unwrap().id), (Id(5), Id(1)));
        let Event::MessagePollVoteAdd(vote) = Event::read("MESSAGE_POLL_VOTE_ADD", r#"{"channel_id":"5","message_id":"6","user_id":"1","answer_id":2}"#).unwrap() else { panic!() };
        assert_eq!((vote.votes.len(), vote.votes[0].answer_id), (1, 2));
        let event = Event::read("PASSIVE_UPDATES", r#"{"guild_id":"5","channels":{"8":"99"}}"#).unwrap();
        assert_eq!(event.name(), "PASSIVE_UPDATES");
        let Event::PassiveUpdates(passive) = event else { panic!() };
        assert_eq!(passive.channels[&Id(8)], Id(99));
        assert!(matches!(Event::read("NEW_THING", "[1]").unwrap(), Event::Unknown(name, _) if name == "NEW_THING"));
        assert!(Event::read("MESSAGE_ACK", "{}").is_err());
    }

    #[test]
    fn reads_a_member_list() {
        let text = r#"{"guild_id":"1","id":"everyone","channel_id":"2","member_count":1,"online_count":1,"groups":[{"id":"online","count":1}],"version":3,"ranges":[[0,99]],
            "ops":[{"op":"SYNC","range":[0,99],"items":[{"group":{"id":"online","count":1}},{"member":{"user":{"id":"9"},"roles":[],"presence":{"status":"online"}}},{},null]},{"op":"DELETE","index":4}]}"#;
        let Event::GuildMemberListUpdate(list) = Event::read("GUILD_MEMBER_LIST_UPDATE", text).unwrap() else { panic!() };
        assert_eq!((list.ops[0].items.len(), list.ops[1].index, list.ops[0].range), (4, Some(4), Some((0, 99))));
        assert_eq!(list.ops[0].items[1].as_ref().unwrap().member.value().unwrap().user.value().unwrap().id, Id(9));
    }

    /// The example of docs/fluxer-bridge/gateway-protocol.md.
    #[test]
    fn reads_ready() {
        let text = include_str!("../../../../../../docs/fluxer-bridge/gateway-protocol.md");
        let from = text.find("### Minimal READY example").unwrap();
        let start = from + text[from..].find("```json").unwrap() + 7;
        let end = start + text[start..].find("```").unwrap();
        let frame: serde_json::Value = serde_json::from_str(&text[start..end]).unwrap();
        let Event::Ready(ready) = Event::read("READY", &frame["d"].to_string()).unwrap() else { panic!() };
        assert_eq!((ready.user.id, ready.guilds[0].id), (Id(1000000000000000001), Id(1100000000000000001)));
        assert_eq!(ready.guilds[0].roles.value().unwrap()[0].permissions.cloned(), Some(base::Permissions::DEFAULT));
    }
}
