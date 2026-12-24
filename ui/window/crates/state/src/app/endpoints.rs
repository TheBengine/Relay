// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/constants/Endpoints.ts

//! Paths below the API. Those with something in them are functions of the same name: `channel_message(channel, message)`.
//! What only sign-in, purchases, OAuth, administration and the public directory ask is left out.

use base::Str;
use std::fmt::Display;

pub const AUTH_SESSIONS: &str = "/auth/sessions";
pub const AUTH_SESSIONS_LOGOUT: &str = "/auth/sessions/logout";
pub const CHANNEL_MESSAGES_BULK: &str = "/channels/messages/bulk";
pub const GUILDS: &str = "/guilds";
pub const READ_STATES_ACK: &str = "/read-states/ack";
pub const GIFS_FEATURED: &str = "/gifs/featured";
pub const GIFS_REGISTER_SHARE: &str = "/gifs/register-share";
pub const GIFS_SEARCH: &str = "/gifs/search";
pub const GIFS_SUGGEST: &str = "/gifs/suggest";
pub const GIFS_TRENDING: &str = "/gifs/trending";
pub const USER_CHANNELS: &str = "/users/@me/channels";
pub const USER_ME: &str = "/users/@me";
pub const USER_MENTIONS: &str = "/users/@me/mentions";
pub const USER_MENTIONS_READ: &str = "/users/@me/mentions/read";
pub const USER_PASSWORD: &str = "/users/@me/password";
pub const USER_DELETE: &str = "/users/@me/delete";
pub const USER_BULK_DELETE_MY_MESSAGES: &str = "/users/@me/messages/bulk-delete-mine";
pub const USER_PROFILE_BADGES_PREVIEW: &str = "/users/@me/profile-badges/preview";
pub const USER_RELATIONSHIPS: &str = "/users/@me/relationships";
pub const USER_THEMES: &str = "/users/@me/themes";
pub const DISCOVERY_GUILDS: &str = "/discovery/guilds";
pub const USER_SAVED_MESSAGES: &str = "/users/@me/saved-messages";
pub const USER_SETTINGS: &str = "/users/@me/settings";

pub fn channel(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}").into()
}
pub fn channel_attachments(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/attachments").into()
}
pub fn channel_attachments_abort(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/attachments/abort").into()
}
pub fn channel_attachments_complete(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/attachments/complete").into()
}
pub fn channel_invites(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/invites").into()
}
pub fn channel_recipient(channel_id: impl Display, user_id: impl Display) -> Str {
    format!("/channels/{channel_id}/recipients/{user_id}").into()
}
pub fn channel_messages(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages").into()
}
pub fn channel_message(channel_id: impl Display, message_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}").into()
}
pub fn channel_message_crosspost(channel_id: impl Display, message_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}/crosspost").into()
}
pub fn channel_message_reaction(channel_id: impl Display, message_id: impl Display, emoji: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}/reactions/{emoji}").into()
}
pub fn channel_message_reaction_users(channel_id: impl Display, message_id: impl Display, emoji: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}/reactions/{emoji}/users").into()
}
pub fn channel_poll_my_answers(channel_id: impl Display, message_id: impl Display) -> Str {
    format!("/channels/{channel_id}/polls/{message_id}/answers/@me").into()
}
pub fn channel_poll_answer_voters(channel_id: impl Display, message_id: impl Display, answer_id: impl Display) -> Str {
    format!("/channels/{channel_id}/polls/{message_id}/answers/{answer_id}").into()
}
pub fn channel_poll_expire(channel_id: impl Display, message_id: impl Display) -> Str {
    format!("/channels/{channel_id}/polls/{message_id}/expire").into()
}
pub fn channel_message_reaction_query(channel_id: impl Display, message_id: impl Display, emoji: impl Display, query: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}/reactions/{emoji}/{query}").into()
}
pub fn channel_message_reactions(channel_id: impl Display, message_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}/reactions").into()
}
pub fn channel_messages_purge(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/purge").into()
}
pub fn channel_pin(channel_id: impl Display, message_id: impl Display) -> Str {
    format!("/channels/{channel_id}/pins/{message_id}").into()
}
pub fn channel_pins(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/pins").into()
}
pub fn channel_pins_ack(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/pins/ack").into()
}
pub fn channel_typing(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/typing").into()
}
pub fn channel_webhooks(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/webhooks").into()
}
pub fn channel_followers(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/followers").into()
}
pub fn channel_slowmode(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/slowmode").into()
}
pub fn channel_call(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/call").into()
}
pub fn channel_call_ring(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/call/ring").into()
}
pub fn channel_call_stop_ringing(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/call/stop-ringing").into()
}
pub fn channel_threads(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/threads").into()
}
pub fn channel_message_threads(channel_id: impl Display, message_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}/threads").into()
}
pub fn channel_threads_archived_public(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/threads/archived/public").into()
}
pub fn channel_threads_archived_private(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/threads/archived/private").into()
}
pub fn channel_threads_joined_archived_private(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/users/@me/threads/archived/private").into()
}
pub fn channel_thread_member(channel_id: impl Display, user_id: impl Display) -> Str {
    format!("/channels/{channel_id}/thread-members/{user_id}").into()
}
pub fn channel_thread_member_settings(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/thread-members/@me/settings").into()
}
pub fn channel_threads_search(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/threads/search").into()
}
pub fn channel_post_data(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/post-data").into()
}
pub fn channel_tags(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/tags").into()
}
pub fn channel_tag(channel_id: impl Display, tag_id: impl Display) -> Str {
    format!("/channels/{channel_id}/tags/{tag_id}").into()
}
pub fn guild(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}").into()
}
pub fn guild_channels(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/channels").into()
}
pub fn guild_member(guild_id: impl Display, query: impl Display) -> Str {
    format!("/guilds/{guild_id}/members/{query}").into()
}
pub fn guild_members_search(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/members-search").into()
}
pub fn guild_member_role(guild_id: impl Display, user_id: impl Display, role_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/members/{user_id}/roles/{role_id}").into()
}
pub fn guild_bans(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/bans").into()
}
pub fn guild_role(guild_id: impl Display, role_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/roles/{role_id}").into()
}
pub fn guild_roles(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/roles").into()
}
pub fn guild_emoji(guild_id: impl Display, emoji_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/emojis/{emoji_id}").into()
}
pub fn guild_emojis(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/emojis").into()
}
pub fn guild_emojis_clone(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/emojis/clone").into()
}
pub fn guild_sticker(guild_id: impl Display, sticker_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/stickers/{sticker_id}").into()
}
pub fn guild_stickers(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/stickers").into()
}
pub fn guild_stickers_clone(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/stickers/clone").into()
}
pub fn emoji_metadata(emoji_id: impl Display) -> Str {
    format!("/emojis/{emoji_id}/metadata").into()
}
pub fn sticker_metadata(sticker_id: impl Display) -> Str {
    format!("/stickers/{sticker_id}/metadata").into()
}
pub fn emoji_source(emoji_id: impl Display) -> Str {
    format!("/emojis/{emoji_id}/source").into()
}
pub fn sticker_source(sticker_id: impl Display) -> Str {
    format!("/stickers/{sticker_id}/source").into()
}
pub fn guild_invites(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/invites").into()
}
pub fn guild_webhooks(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/webhooks").into()
}
pub fn invite(code: impl Display) -> Str {
    format!("/invites/{code}").into()
}
pub fn gift(code: impl Display) -> Str {
    format!("/gifts/{code}").into()
}
pub fn gift_redeem(code: impl Display) -> Str {
    format!("/gifts/{code}/redeem").into()
}
pub fn user_channel_pin(channel_id: impl Display) -> Str {
    format!("/users/@me/channels/{channel_id}/pin").into()
}
pub fn user_guilds(guild_id: impl Display) -> Str {
    format!("/users/@me/guilds/{guild_id}").into()
}
pub fn channel_bulk_delete_my_messages(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/bulk-delete-mine").into()
}
pub fn user_mention(message_id: impl Display) -> Str {
    format!("/users/@me/mentions/{message_id}").into()
}
pub fn user_note(user_id: impl Display) -> Str {
    format!("/users/@me/notes/{user_id}").into()
}
pub fn user_profile(query: impl Display) -> Str {
    format!("/users/{query}/profile").into()
}
pub fn user_relationship(user_id: impl Display) -> Str {
    format!("/users/@me/relationships/{user_id}").into()
}
pub fn user_saved_message(message_id: impl Display) -> Str {
    format!("/users/@me/saved-messages/{message_id}").into()
}
pub fn user_favorite_memes(query: impl Display) -> Str {
    format!("/users/{query}/memes").into()
}
pub fn user_favorite_meme(query: impl Display, meme_id: impl Display) -> Str {
    format!("/users/{query}/memes/{meme_id}").into()
}
pub fn user_favorite_gifs_resolve(query: impl Display) -> Str {
    format!("/users/{query}/favorite-gifs/resolve").into()
}
pub fn channel_message_favorite_memes(channel_id: impl Display, message_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}/memes").into()
}
pub fn stream_preview(stream_key: impl Display) -> Str {
    format!("/streams/{stream_key}/preview").into()
}
pub fn user_guild_settings(guild_id: impl Display) -> Str {
    format!("/users/@me/guilds/{guild_id}/settings").into()
}
pub fn webhook(webhook_id: impl Display) -> Str {
    format!("/webhooks/{webhook_id}").into()
}
pub fn report_flow(target_type: impl Display) -> Str {
    format!("/reports/flows/{target_type}").into()
}
pub fn report_flow_submissions(target_type: impl Display) -> Str {
    format!("/reports/flows/{target_type}/submissions").into()
}
pub fn discovery_join(guild_id: impl Display) -> Str {
    format!("/discovery/guilds/{guild_id}/join").into()
}
