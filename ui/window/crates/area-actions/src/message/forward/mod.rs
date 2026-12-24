// SPDX-License-Identifier: AGPL-3.0-or-later

//! The window that asks where a message is to be forwarded to.

mod forward_default_destinations;
mod forward_destination_icon;
mod forward_destination_selection;
mod forward_message_preview;
mod forward_message_preview_content;
mod forward_modal;
mod relay_forward_notice;
mod use_forward_destinations;

pub use forward_modal::open_forward_modal;

use base::Id;

/// Only these files and previews of a message; without either it is the whole message.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForwardMediaSelection {
    pub attachment_ids: Option<Vec<Id>>,
    pub embed_indices: Option<Vec<usize>>,
}
