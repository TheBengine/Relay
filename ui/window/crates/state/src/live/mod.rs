// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/events/EventRouter.ts

//! What each event of the server does to the stores, in the order of the source.
//!
//! What it does to parts of the window that are not in this crate (calls, stages, notifications, ...) is told by
//! [`on_news`], at the moment at which the source calls them.

mod channel;
mod connection;
mod guild;
mod member;
mod message;
mod news;
mod reaction;
mod ready;
mod relationship;
mod thread;
mod user;

pub use connection::restore_presence_of_account;
pub use news::{on_news, News};
pub(crate) use ready::all_channels;

#[allow(unused_imports)] // a store's own method goes first
use crate::*;
use host::gateway::{on_event, Event};
use news::tell;

/// Every event there is stands here, so that a new one cannot be forgotten: the compiler asks for it.
fn route(event: &Event) {
    match event {
        Event::Ready(data) => ready::handle_ready(data),
        // The session itself takes the new token.
        Event::AuthSessionChange(data) => {
            if let Some(hash) = data.new_auth_session_id_hash.value().filter(|hash| !hash.is_empty()) {
                tell(News::AuthSession(Some(hash.clone())));
            }
        }
        Event::UserUpdate(data) => user::handle_user_update(data),
        Event::UserSettingsUpdate(data) => user::handle_user_settings_update(data),
        Event::UserGuildSettingsUpdate(data) => user::handle_user_guild_settings_update(data),
        Event::UserPinnedDmsUpdate(data) => user_pinned_dm().set_pinned_dms(data),
        Event::UserNoteUpdate(data) => user_note().update_user_note(data.id, data.note.value().map_or("", |note| note)),
        Event::UserConnectionsUpdate(data) => tell(News::Connections(data.clone())),
        Event::WebAuthnCredentialsUpdate(data) => web_authn_credentials().set_credentials(data),

        Event::GuildCreate(data) => guild::handle_guild_create(data, false),
        // The connection itself remembers that this community is complete.
        Event::GuildSync(data) => guild::handle_guild_create(data, true),
        Event::GuildUpdate(data) => guild::handle_guild_update(data),
        Event::GuildDelete(data) => guild::handle_guild_delete(data),
        Event::GuildBanAdd(data) => guild_bans().note_ban(data.guild_id, data.user.id),
        Event::GuildBanRemove(data) => guild_bans().note_unban(data.guild_id, data.user.id),
        Event::GuildEmojisUpdate(data) => emoji().handle_guild_emoji_updated(data.guild_id, &data.emojis),
        Event::GuildStickersUpdate(data) => emoji_sticker().handle_guild_stickers_update(data.guild_id, &data.stickers),
        Event::GuildCountsUpdate(data) => guild_count().handle_counts_response(&data.counts),
        Event::GuildHealthUpdate(data) => guild::handle_guild_health_update(data),
        Event::ChannelMemberCountsUpdate(data) => channel_member_count().handle_counts_response(&data.counts),
        Event::GuildRoleCreate(data) => guild::handle_guild_role_create(data),
        Event::GuildRoleUpdate(data) => guild::handle_guild_role_update(data),
        Event::GuildRoleDelete(data) => guild::handle_guild_role_delete(data),
        Event::GuildRoleUpdateBulk(data) => guild::handle_guild_role_update_bulk(data),
        Event::PassiveUpdates(data) => guild::handle_passive_updates(data),

        Event::GuildMemberAdd(data) => member::handle_guild_member_add(data),
        Event::GuildMemberUpdate(data) => member::handle_guild_member_update(data),
        Event::GuildMemberRemove(data) => member::handle_guild_member_remove(data),
        Event::GuildMembersChunk(data) => member::handle_guild_members_chunk(data),
        Event::GuildMemberListUpdate(data) => member_sidebar().handle_guild_member_list_update(data),
        Event::PresenceUpdate(data) => presence().handle_presence_update(data),

        Event::ChannelCreate(data) => channel::handle_channel_create(data),
        Event::ChannelUpdate(data) => channel::handle_channel_update(data),
        Event::ChannelUpdateBulk(data) => channel::handle_channel_update_bulk(data),
        Event::ChannelDelete(data) => channel::handle_channel_delete(data),
        Event::ChannelPinsUpdate(data) => channel::handle_channel_pins_update(data),
        Event::ChannelPinsAck(data) => channel::handle_channel_pins_ack(data),
        Event::ChannelRecipientAdd(data) => {
            channels().handle_channel_recipient_add(data);
            tell(News::PlacesChanged);
        }
        Event::ChannelRecipientRemove(data) => {
            channels().handle_channel_recipient_remove(data);
            tell(News::PlacesChanged);
        }

        Event::ThreadCreate(data) => thread::handle_thread_create(data),
        Event::ThreadUpdate(data) => thread::handle_thread_update(data),
        Event::ThreadDelete(data) => thread::handle_thread_delete(data),
        Event::ThreadListSync(data) => thread::handle_thread_list_sync(data),
        Event::ThreadMemberUpdate(data) => thread::handle_thread_member_update(data),
        Event::ThreadMembersUpdate(data) => thread::handle_thread_members_update(data),
        // Its panel belongs to the thread options, which Relay does not offer.
        Event::ThreadMemberListUpdate(_) => {}
        Event::ForumUnreads(data) => thread::handle_forum_unreads(data),

        Event::MessageCreate(data) => message::handle_message_create(data),
        Event::MessageUpdate(data) => message::handle_message_update(data),
        Event::MessageDelete(data) => message::handle_message_delete(data),
        Event::MessageDeleteBulk(data) => message::handle_message_delete_bulk(data),
        Event::MessageAck(data) => message::handle_message_ack(data),
        Event::RecentMentionDelete(data) => message::handle_recent_mention_delete(data),
        Event::SavedMessageCreate(data) => message::handle_saved_message_create(data),
        Event::SavedMessageDelete(data) => message::handle_saved_message_delete(data),
        Event::TypingStart(data) => message::handle_typing_start(data),
        Event::MessagePollVoteAdd(data) | Event::MessagePollVoteAddMany(data) => reaction::apply_votes(true, data),
        Event::MessagePollVoteRemove(data) | Event::MessagePollVoteRemoveMany(data) => reaction::apply_votes(false, data),
        Event::MessagePollOwnVotesUpdate(data) => reaction::handle_message_poll_own_votes_update(data),
        Event::MessageReactionAdd(data) => reaction::handle_message_reaction(data, true),
        Event::MessageReactionAddMany(data) => reaction::handle_message_reaction_add_many(data),
        Event::MessageReactionRemove(data) => reaction::handle_message_reaction(data, false),
        Event::MessageReactionRemoveAll(data) => reaction::handle_message_reaction_remove_all(data),
        Event::MessageReactionRemoveEmoji(data) => reaction::handle_message_reaction_remove_emoji(data),

        Event::VoiceStateUpdate(data) => {
            if let (Some(guild_id), Some(member)) = (data.guild_id.cloned(), data.member.value()) {
                guild_members().hydrate_if_missing(guild_id, member);
            }
            tell(News::VoiceState(data.clone()));
        }
        Event::VoiceServerUpdate(data) => tell(News::VoiceServer(data.clone())),
        Event::VoiceSignal(data) => tell(News::VoiceSignal(data.clone())),
        Event::VoiceJoinQueued(data) => tell(News::VoiceJoinQueued(data.clone())),
        Event::CallCreate(data) => tell(News::CallCreated(data.clone())),
        Event::CallUpdate(data) => tell(News::CallChanged(data.clone())),
        Event::CallDelete(data) => tell(News::CallEnded(data.channel_id)),
        Event::StageInstanceCreate(data) | Event::StageInstanceUpdate(data) => tell(News::StageInstance(data.clone())),
        Event::StageInstanceDelete(data) => tell(News::StageInstanceGone(data.clone())),
        Event::StageCountsUpdate(data) => tell(News::StageCounts(data.clone())),
        Event::StageAudienceListUpdate(data) => tell(News::StageAudience(data.clone())),
        Event::StageVoiceStatesSync(data) => tell(News::StageVoiceStates(data.clone())),
        Event::EntranceSoundPlay(data) => tell(News::EntranceSound(data.clone())),

        Event::InviteCreate(data) => invites().handle_invite_create(data),
        Event::InviteDelete(data) => invites().handle_invite_delete(&data.code),
        Event::RelationshipAdd(data) => relationship::handle_relationship_change(data, false),
        Event::RelationshipUpdate(data) => relationship::handle_relationship_change(data, true),
        Event::RelationshipRemove(data) => relationship::handle_relationship_remove(data),
        Event::WebhooksUpdate(data) => tell(News::WebhooksChanged { guild_id: data.guild_id, channel_id: data.channel_id }),
        Event::FavoriteMemeCreate(data) => favorite_memes().create_meme(data),
        Event::FavoriteMemeUpdate(data) => favorite_memes().update_meme(data),
        Event::FavoriteMemeDelete(data) => favorite_memes().delete_meme(data.id),

        // `OPERATOR_PASS_UPDATE` (Fluxer's own service) and `SESSIONS_REPLACE` (nothing in the source either) among them.
        // The connection writes the name down.
        Event::Unknown(..) => {}
    }
}

pub fn start() {
    on_event(|event| rx::batch(|| rx::untracked(|| route(event)))).forever();
    crate::slots::CHANNEL_GONE.fill(|id| news::tell(News::ChannelGone(id)));
    connection::start();
}

#[cfg(test)]
mod tests;
