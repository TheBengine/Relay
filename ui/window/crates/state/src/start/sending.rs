// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::messaging::{message_edit, message_focus, message_queue, message_reply, messaging_drafts, upload};

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    messaging_drafts::start();
    message_edit::start();
    message_focus::start();
    message_reply::start();
    upload::cloud_upload::start();
    message_queue::start();
    crate::typing::rolling_typing_store::start();
}
