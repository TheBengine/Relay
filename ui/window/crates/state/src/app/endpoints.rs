// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/constants/Endpoints.ts

//! Paths below the API. Those with something in them are functions of the same name: `channel_message(channel, message)`.
//! What only sign-in, purchases, OAuth, administration and the public directory ask is left out.

use base::Str;
use std::fmt::Display;

pub const INSTANCE_BADGES: &str = "/instance/badges";
pub const ATTACHMENTS_REFRESH_URLS: &str = "/attachments/refresh-urls";
pub const USER_ATTACHMENT_TOKEN: &str = "/users/@me/attachment-token";
pub const AUTH_SESSIONS: &str = "/auth/sessions";
pub const AUTH_SESSIONS_LOGOUT: &str = "/auth/sessions/logout";
pub const SUDO_WEBAUTHN_OPTIONS: &str = "/users/@me/sudo/webauthn/authentication-options";
pub const CHANNEL_MESSAGES_BULK: &str = "/channels/messages/bulk";
pub const GUILDS: &str = "/guilds";
pub const STAGE_INSTANCES: &str = "/stage-instances";
pub const USER_GIFTS: &str = "/users/@me/gifts";
pub const USER_GIFT_LINKS: &str = "/users/@me/gifts/links";
pub const READ_STATES_ACK: &str = "/read-states/ack";
pub const GIFS_FEATURED: &str = "/gifs/featured";
pub const GIFS_REGISTER_SHARE: &str = "/gifs/register-share";
pub const GIFS_SEARCH: &str = "/gifs/search";
pub const GIFS_SUGGEST: &str = "/gifs/suggest";
pub const GIFS_TRENDING: &str = "/gifs/trending";
pub const UNFURL: &str = "/unfurl";
pub const USER_CHANNELS: &str = "/users/@me/channels";
pub const USER_GUILDS_LIST: &str = "/users/@me/guilds";
pub const USER_ME: &str = "/users/@me";
pub const USER_TERMS_ACCEPTANCE: &str = "/users/@me/terms-acceptance";
pub const USER_DATE_OF_BIRTH: &str = "/users/@me/date-of-birth";
pub const USER_DATE_OF_BIRTH_SKIP: &str = "/users/@me/date-of-birth/skip";
pub const USER_AGE_RANGE: &str = "/users/@me/age-range";
pub const USER_CLAIM: &str = "/users/@me/claim";
pub const USER_EMAIL_VERIFICATION_SEND: &str = "/users/@me/email-verification/send";
pub const USER_EMAIL_VERIFICATION_CONFIRM: &str = "/users/@me/email-verification/confirm";
pub const USER_SUDO_EMAIL_CODE: &str = "/users/@me/sudo/email-code";
pub const USER_MENTIONS: &str = "/users/@me/mentions";
pub const USER_MENTIONS_READ: &str = "/users/@me/mentions/read";
pub const USER_MFA_BACKUP_CODES: &str = "/users/@me/mfa/backup-codes";
pub const USER_MFA_BACKUP_CODES_CHALLENGE_START: &str = "/users/@me/mfa/backup-codes/challenge";
pub const USER_MFA_BACKUP_CODES_CHALLENGE_RESEND: &str = "/users/@me/mfa/backup-codes/challenge/resend";
pub const USER_MFA_BACKUP_CODES_CHALLENGE_VERIFY: &str = "/users/@me/mfa/backup-codes/challenge/verify";
pub const USER_MFA_BACKUP_CODES_CHALLENGE_REGENERATE: &str = "/users/@me/mfa/backup-codes/challenge/regenerate";
pub const USER_MFA_TOTP_DISABLE: &str = "/users/@me/mfa/totp/disable";
pub const USER_MFA_TOTP_ENABLE: &str = "/users/@me/mfa/totp/enable";
pub const USER_AUTHORIZED_IPS: &str = "/users/@me/authorized-ips";
pub const USER_MFA_WEBAUTHN_CREDENTIALS: &str = "/users/@me/mfa/webauthn/credentials";
pub const USER_MFA_WEBAUTHN_REGISTRATION_OPTIONS: &str = "/users/@me/mfa/webauthn/credentials/registration-options";
pub const USER_MFA_WEBAUTHN_TWO_FACTOR: &str = "/users/@me/mfa/webauthn/two-factor";
pub const USER_MFA_WEBAUTHN_MIGRATION: &str = "/users/@me/mfa/webauthn/migration";
pub const USER_MFA_WEBAUTHN_MIGRATION_REGISTRATION_OPTIONS: &str = "/users/@me/mfa/webauthn/migration/registration-options";
pub const USER_EMAIL_CHANGE_START: &str = "/users/@me/email-change/start";
pub const USER_EMAIL_CHANGE_RESEND_ORIGINAL: &str = "/users/@me/email-change/resend-original";
pub const USER_EMAIL_CHANGE_VERIFY_ORIGINAL: &str = "/users/@me/email-change/verify-original";
pub const USER_EMAIL_CHANGE_REQUEST_NEW: &str = "/users/@me/email-change/request-new";
pub const USER_EMAIL_CHANGE_RESEND_NEW: &str = "/users/@me/email-change/resend-new";
pub const USER_EMAIL_CHANGE_VERIFY_NEW: &str = "/users/@me/email-change/verify-new";
pub const USER_EMAIL_CHANGE_BOUNCED_REQUEST_NEW: &str = "/users/@me/email-change/bounced/request-new";
pub const USER_EMAIL_CHANGE_BOUNCED_RESEND_NEW: &str = "/users/@me/email-change/bounced/resend-new";
pub const USER_EMAIL_CHANGE_BOUNCED_VERIFY_NEW: &str = "/users/@me/email-change/bounced/verify-new";
pub const USER_PASSWORD_CHANGE_START: &str = "/users/@me/password-change/start";
pub const USER_PASSWORD_CHANGE_RESEND: &str = "/users/@me/password-change/resend";
pub const USER_PASSWORD_CHANGE_VERIFY: &str = "/users/@me/password-change/verify";
pub const USER_PASSWORD_CHANGE_COMPLETE: &str = "/users/@me/password-change/complete";
pub const USER_PASSWORD: &str = "/users/@me/password";
pub const USER_RECOVERY_KIT: &str = "/users/@me/recovery-kit";
pub const USER_SSO_LINK_START: &str = "/users/@me/sso/link/start";
pub const USER_SSO_UNLINK: &str = "/users/@me/sso";
pub const USER_DISABLE: &str = "/users/@me/disable";
pub const USER_DELETE: &str = "/users/@me/delete";
pub const USER_BULK_DELETE_MY_MESSAGES: &str = "/users/@me/messages/bulk-delete-mine";
pub const USER_PREMIUM_RESET: &str = "/users/@me/premium/reset";
pub const USER_HARVEST: &str = "/users/@me/harvest";
pub const USER_HARVEST_FILTERED: &str = "/users/@me/harvest/filtered";
pub const USER_HARVEST_LATEST: &str = "/users/@me/harvest/latest";
pub const USER_PRELOAD_MESSAGES: &str = "/users/@me/preload-messages";
pub const USER_CHECK_TAG: &str = "/users/check-tag";
pub const USER_PROFILE_BADGES_PREVIEW: &str = "/users/@me/profile-badges/preview";
pub const USER_RELATIONSHIPS: &str = "/users/@me/relationships";
pub const USER_THEMES: &str = "/users/@me/themes";
pub const DISCOVERY_CATEGORIES: &str = "/discovery/categories";
pub const DISCOVERY_GUILDS: &str = "/discovery/guilds";
pub const USER_SAVED_MESSAGES: &str = "/users/@me/saved-messages";
pub const USER_ENTRANCE_SOUNDS: &str = "/users/@me/entrance-sounds";
pub const USER_ENTRANCE_SOUND_SELECTIONS: &str = "/users/@me/entrance-sound-selections";
pub const USER_SETTINGS: &str = "/users/@me/settings";
pub const USER_VOICE_ACTIVITY_SHARING: &str = "/users/@me/settings/voice-activity-sharing";
pub const USER_GUILD_SETTINGS_ME: &str = "/users/@me/guilds/@me/settings";
pub const USER_PUSH_SUBSCRIBE: &str = "/users/@me/push/subscribe";
pub const USER_PUSH_ROTATE: &str = "/users/@me/push/rotate";
pub const USER_PUSH_SUBSCRIPTIONS: &str = "/users/@me/push/subscriptions";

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
pub fn channel_message_attachment(channel_id: impl Display, message_id: impl Display, attachment_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}/attachments/{attachment_id}").into()
}
pub fn channel_message_crosspost(channel_id: impl Display, message_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}/crosspost").into()
}
pub fn channel_message_crosspost_source(channel_id: impl Display, message_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/{message_id}/crosspost-source").into()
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
pub fn channel_follower_stats(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/follower-stats").into()
}
pub fn channel_rtc_regions(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/rtc-regions").into()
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
pub fn guild_ban(guild_id: impl Display, user_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/bans/{user_id}").into()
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
pub fn guild_role_hoist_positions(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/roles/hoist-positions").into()
}
pub fn guild_self_assignable_roles(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/self-assignable-roles").into()
}
pub fn guild_delete(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/delete").into()
}
pub fn guild_voice_state(guild_id: impl Display, user_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/voice-states/{user_id}").into()
}
pub fn stage_instance(channel_id: impl Display) -> Str {
    format!("/stage-instances/{channel_id}").into()
}
pub fn guild_transfer_ownership(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/transfer-ownership").into()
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
pub fn guild_vanity_url(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/vanity-url").into()
}
pub fn guild_webhooks(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/webhooks").into()
}
pub fn guild_audit_logs(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/audit-logs").into()
}
pub fn invite(code: impl Display) -> Str {
    format!("/invites/{code}").into()
}
pub fn invite_visit(code: impl Display) -> Str {
    format!("/invites/{code}/visit").into()
}
pub fn gift(code: impl Display) -> Str {
    format!("/gifts/{code}").into()
}
pub fn gift_redeem(code: impl Display) -> Str {
    format!("/gifts/{code}/redeem").into()
}
pub fn user_gift(code: impl Display) -> Str {
    format!("/users/@me/gifts/{code}").into()
}
pub fn user_gift_link(code: impl Display) -> Str {
    format!("/users/@me/gifts/{code}/link").into()
}
pub fn user_channel_pin(channel_id: impl Display) -> Str {
    format!("/users/@me/channels/{channel_id}/pin").into()
}
pub fn user_guilds(guild_id: impl Display) -> Str {
    format!("/users/@me/guilds/{guild_id}").into()
}
pub fn user_guild_bulk_delete_my_messages(guild_id: impl Display) -> Str {
    format!("/users/@me/guilds/{guild_id}/messages/bulk-delete-mine").into()
}
pub fn channel_bulk_delete_my_messages(channel_id: impl Display) -> Str {
    format!("/channels/{channel_id}/messages/bulk-delete-mine").into()
}
pub fn user_guild_visit(guild_id: impl Display) -> Str {
    format!("/users/@me/guild-visits/{guild_id}").into()
}
pub fn user_guild_visit_join(guild_id: impl Display) -> Str {
    format!("/users/@me/guild-visits/{guild_id}/join").into()
}
pub fn user_mention(message_id: impl Display) -> Str {
    format!("/users/@me/mentions/{message_id}").into()
}
pub fn user_mfa_webauthn_credential(credential_id: impl Display) -> Str {
    format!("/users/@me/mfa/webauthn/credentials/{credential_id}").into()
}
pub fn user_harvest_download(harvest_id: impl Display) -> Str {
    format!("/users/@me/harvest/{harvest_id}/download").into()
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
pub fn user_entrance_sound(sound_id: impl Display) -> Str {
    format!("/users/@me/entrance-sounds/{sound_id}").into()
}
pub fn voice_channel_entrance_sound(channel_id: impl Display) -> Str {
    format!("/voice/channels/{channel_id}/entrance-sound").into()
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
pub fn stream_preview_upload_url(stream_key: impl Display) -> Str {
    format!("/streams/{stream_key}/preview/upload-url").into()
}
pub fn user_guild_settings(guild_id: impl Display) -> Str {
    format!("/users/@me/guilds/{guild_id}/settings").into()
}
pub fn user_push_subscription(subscription_id: impl Display) -> Str {
    format!("/users/@me/push/subscriptions/{subscription_id}").into()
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
pub fn guild_discovery(guild_id: impl Display) -> Str {
    format!("/guilds/{guild_id}/discovery").into()
}
pub fn discovery_join(guild_id: impl Display) -> Str {
    format!("/discovery/guilds/{guild_id}/join").into()
}
pub fn discovery_channel_preview(guild_id: impl Display, channel_id: impl Display) -> Str {
    format!("/discovery/guilds/{guild_id}/channels/{channel_id}").into()
}
