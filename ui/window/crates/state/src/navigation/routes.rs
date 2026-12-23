// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/app/Routes.ts, the paths that lead to channels

use base::{Id, Str};

pub const ME: &str = "/channels/@me";
pub const FAVORITES: &str = "/channels/@favorites";
pub const DISCOVER: &str = "/channels/@explore";

pub fn dm_channel(channel_id: Id) -> Str {
    format!("/channels/@me/{channel_id}").into()
}
pub fn favorites_channel(channel_id: Id) -> Str {
    format!("/channels/@favorites/{channel_id}").into()
}
pub fn guild_members(guild_id: Id) -> Str {
    format!("/channels/{guild_id}/members").into()
}
pub fn guild_roles(guild_id: Id) -> Str {
    format!("/channels/{guild_id}/roles").into()
}
pub fn guild_channel(guild_id: Id, channel_id: Option<Id>) -> Str {
    match channel_id {
        Some(channel_id) => format!("/channels/{guild_id}/{channel_id}").into(),
        None => format!("/channels/{guild_id}").into(),
    }
}
pub fn channel_message(guild_id: Id, channel_id: Id, message_id: Id) -> Str {
    format!("/channels/{guild_id}/{channel_id}/{message_id}").into()
}
pub fn thread_panel(guild_id: Id, channel_id: Id, thread_id: Id, message_id: Option<Id>) -> Str {
    let message = message_id.map(|id| format!("/{id}")).unwrap_or_default();
    format!("/channels/{guild_id}/{channel_id}/threads/{thread_id}{message}").into()
}
pub fn dm_channel_message(channel_id: Id, message_id: Id) -> Str {
    format!("/channels/@me/{channel_id}/{message_id}").into()
}
pub fn favorites_channel_message(channel_id: Id, message_id: Id) -> Str {
    format!("/channels/@favorites/{channel_id}/{message_id}").into()
}
