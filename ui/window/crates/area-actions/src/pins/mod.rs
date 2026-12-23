// SPDX-License-Identifier: AGPL-3.0-or-later

//! The messages pinned in a channel. Pinning itself: `state::channel::channel_pins_commands::{pin, unpin}`.

pub mod channel_pins_button;
pub mod channel_pins_content;
pub mod channel_pins_popout;

use state::slots;
use view::prelude::*;

pub(crate) fn register() {
    slots::CHANNEL_PINS_BUTTON.fill(|channel| jsx! { <channel_pins_button::ChannelPinsButton channel={channel} /> });
}
