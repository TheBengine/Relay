// SPDX-License-Identifier: AGPL-3.0-or-later

//! The window that sends a message on to other channels and people.

pub mod forward_default_destinations;
pub mod forward_destination_icon;
pub mod forward_message_preview;
pub mod forward_message_preview_content;
pub mod forward_modal;
pub mod use_forward_destinations;

use base::Id;
use forward_modal::ForwardModal;
use state::slots::MessageForward;
use state::user::account_limit_utils::block_if_account_limited;
use state::users;
use ui::commands::modal_commands;
use view::prelude::*;

/// `ForwardMediaSelection`: only these files, or only these previews; neither: the whole message.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaSelection {
    pub attachment_ids: Option<Vec<Id>>,
    pub embed_indices: Option<Vec<usize>>,
}

/// `requestMessageForward`
pub(crate) fn request_message_forward(asked: MessageForward) {
    if asked.message.is_client_system_message() || rx::untracked(|| users().current_user()).is_none() {
        return;
    }
    if block_if_account_limited() {
        return;
    }
    modal_commands::push(move || {
        let MessageForward { message, source_channel, attachment_ids, embed_indices, on_success } = asked.clone();
        let selection = MediaSelection {
            attachment_ids: Some(attachment_ids).filter(|ids| !ids.is_empty()),
            embed_indices: Some(embed_indices).filter(|indices| !indices.is_empty()),
        };
        jsx! {
            <ForwardModal message={message} source_channel={source_channel} media_selection={selection} on_forward_success={on_success} />
        }
    });
}
