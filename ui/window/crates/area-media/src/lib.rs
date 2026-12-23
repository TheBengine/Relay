// SPDX-License-Identifier: AGPL-3.0-or-later

//! P5: attachments, embeds, players and media viewer.

pub mod attachments;
pub mod embeds;
pub mod media;
pub mod message;
pub mod messaging;
pub mod place;
pub mod player;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    state::slots::MESSAGE_ATTACHMENTS.fill(message::message_attachments::message_attachments);
}

/// Reads what the last visit left behind. Runs once, after `register`.
pub fn start() {
    player::video_volume::start();
}
