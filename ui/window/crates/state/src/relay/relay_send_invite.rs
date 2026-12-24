// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/guild_admin/RelaySendInvite.ts

//! An invitation for one friend. A Relay link is a secret the window never holds, and an encrypted community's works for
//! one person, so the core makes one for each friend and sends it itself.

use crate::channel::private_channel_commands::ensure_dm_channel;
use crate::messaging::message_commands;
use base::{wire, Id};
use host::http::{self, Error};
use serde_json::json;

/// Makes an invitation to `guild` and sends it to the person, in `known_channel` or the conversation with them.
pub async fn relay_send_invite(guild: Id, user: Id, known_channel: Option<Id>) -> Result<(), Error> {
    let channel = match known_channel {
        Some(channel) => channel,
        None => ensure_dm_channel(user).await?,
    };
    let sent: wire::Message = http::post(format!("/guilds/{guild}/relay-invite")).json(&json!({"channel_id": channel})).send().await?;
    // The conversation is not told about a message this window sent.
    message_commands::create_optimistic(channel, &sent);
    Ok(())
}
