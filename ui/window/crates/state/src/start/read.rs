// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{forum, guild, notification, read_state};

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    read_state::read_state_ack_journal::start();
    guild::guild_read_state::start();
    forum::forum_read_state::start();
    notification::notification_auto_ack::start();
    notification::notification::start();
    notification::inbox::start();
    notification::mention_feed::start();
    notification::mention_frecency::start();
    notification::sound::start();
    notification::unread_channels::start();
    crate::voice::start();
    crate::app::resettable_states::register("Dimension", || ui_base::state::dimension::dimension().reset());
}
