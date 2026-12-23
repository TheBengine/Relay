// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/commands/ChannelPinsCommands.tsx

use super::channel_pins::WirePin;
use crate::app::endpoints;
use crate::slots::{self, ErrorDialog};
use crate::{channel_pins, channels, guild_mature_content_agree, message_references};
use base::constants::api_error_codes::api_error_codes;
use base::wire::{self, When};
use base::{tr, Id};
use host::http::{self, Error};
use host::log::Logger;
use rx::untracked;
use serde::Deserialize;

const LOGGER: Logger = Logger::new("Pins");
const PIN_PAGE_SIZE: u32 = 25;

#[derive(Default, Deserialize)]
#[serde(default)]
struct ChannelPinsPayload {
    items: Vec<WirePin>,
    has_more: bool,
}

fn should_block_pins_fetch(channel_id: Id) -> bool {
    untracked(|| match channels().get_channel(channel_id) {
        Some(channel) if !channel.is_private() => {
            guild_mature_content_agree().should_show_gate(Some(channel.id), channel.guild_id)
        }
        _ => false,
    })
}

/// Empty when it failed.
async fn fetch_pins_page(channel_id: Id, before: Option<f64>) -> Vec<wire::Message> {
    channel_pins().handle_fetch_pending(channel_id);
    let request = http::get(endpoints::channel_pins(channel_id)).query("limit", PIN_PAGE_SIZE);
    let request = request.query_if("before", before.map(|at| When::from_ms(at).iso()));
    match request.send::<Option<ChannelPinsPayload>>().await {
        Ok(payload) => {
            let payload = payload.unwrap_or_default();
            let messages: Vec<wire::Message> = payload.items.iter().map(|pin| pin.message.clone()).collect();
            rx::batch(|| {
                message_references().handle_messages_fetch_success(&messages);
                channel_pins().handle_channel_pins_fetch_success(channel_id, &payload.items, payload.has_more);
            });
            messages
        }
        Err(error) => {
            LOGGER.error(format!("Failed to fetch pins for channel {channel_id}: {error}"));
            channel_pins().handle_channel_pins_fetch_error(channel_id);
            Vec::new()
        }
    }
}

pub async fn fetch(channel_id: Id) -> Vec<wire::Message> {
    if should_block_pins_fetch(channel_id) {
        channel_pins().handle_channel_pins_fetch_success(channel_id, &[], false);
        return Vec::new();
    }
    fetch_pins_page(channel_id, None).await
}

pub async fn load_more(channel_id: Id) -> Vec<wire::Message> {
    if should_block_pins_fetch(channel_id) {
        channel_pins().handle_channel_pins_fetch_success(channel_id, &[], false);
        return Vec::new();
    }
    let before = untracked(|| {
        let may = channel_pins().get_has_more(channel_id) && !channel_pins().get_is_loading(channel_id);
        channel_pins().get_oldest_pinned_at(channel_id).filter(|_| may)
    });
    let Some(before) = before else { return Vec::new() };
    LOGGER.debug(format!("Loading more pins for channel {channel_id}"));
    fetch_pins_page(channel_id, Some(before)).await
}

/// `PinFailedModal`
fn show_pin_failure_modal(error: &Error, is_unpin: bool) {
    let restricted = [api_error_codes::CANNOT_SEND_MESSAGES_TO_USER, api_error_codes::COMMUNITY_MEMBER_DMS_DISABLED];
    slots::ERROR_DIALOG.call(ErrorDialog {
        title: if is_unpin { tr!("Failed to unpin message") } else { tr!("Failed to pin message") },
        message: if restricted.iter().any(|code| error.has_code(code)) {
            tr!("You cannot interact with this user right now.")
        } else {
            tr!("Something went wrong. Try again later.")
        },
    });
}

/// When it fails the person is told.
pub async fn pin(channel_id: Id, message_id: Id) {
    match http::put(endpoints::channel_pin(channel_id, message_id)).done().await {
        Ok(()) => LOGGER.debug(format!("Pinned message {message_id} in channel {channel_id}")),
        Err(error) => {
            LOGGER.error(format!("Failed to pin message {message_id} in channel {channel_id}: {error}"));
            show_pin_failure_modal(&error, false);
        }
    }
}

/// When it fails the person is told.
pub async fn unpin(channel_id: Id, message_id: Id) {
    match http::delete(endpoints::channel_pin(channel_id, message_id)).done().await {
        Ok(()) => LOGGER.debug(format!("Unpinned message {message_id} from channel {channel_id}")),
        Err(error) => {
            LOGGER.error(format!("Failed to unpin message {message_id} from channel {channel_id}: {error}"));
            show_pin_failure_modal(&error, true);
        }
    }
}
