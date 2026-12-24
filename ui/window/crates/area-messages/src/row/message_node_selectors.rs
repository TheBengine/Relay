// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageNodeSelectors.ts

use base::Id;

pub fn get_message_selector(channel: Option<Id>, message: Option<Id>) -> String {
    let part = |name: &str, id: Option<Id>| match id {
        Some(id) => format!("[{name}=\"{id}\"]"),
        None => format!("[{name}]"),
    };
    part("data-channel-id", channel) + &part("data-message-id", message)
}

