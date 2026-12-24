// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/alerts/CloseDMConfirmation.tsx and DMCloseFailedModal.tsx

use super::group_requests::{show_generic_error_modal_later, toast_success};
use base::{tr, Id};
use host::log::Logger;
use shared::confirm_modal::{ConfirmModal, Work};
use state::channel::channel_commands::{self, RemoveChannelOptions};
use state::navigation::{router_utils, routes};
use state::selected_channel;
use ui::commands::modal_commands;
use ui::ButtonVariant;
use view::prelude::*;

const LOGGER: Logger = Logger::new("CloseDMConfirmation");

/// The conversation in the address is gone: back to the friends page.
pub fn leave_page_of(channel_id: Id) {
    if rx::untracked(|| selected_channel().selected_channel_ids().get(&Id::ME)) == Some(channel_id) {
        router_utils::transition_to(routes::ME);
    }
}

pub fn show_close_dm_confirmation(channel_id: Id, display_name: Str) {
    let close = Callback::new(move |_: bool| -> Option<Work> {
        Some(Box::pin(async move {
            match channel_commands::remove(channel_id, false, RemoveChannelOptions::default()).await {
                Ok(()) => {
                    leave_page_of(channel_id);
                    toast_success(tr!("DM closed"));
                }
                Err(error) => {
                    LOGGER.error(format!("Failed to close DM: {error}"));
                    show_generic_error_modal_later(tr!("Couldn't close DM"), tr!("Try again in a moment."));
                }
            }
            true
        }))
    });
    modal_commands::push(move || jsx! {
        <ConfirmModal
            title={tr!("Close DM")}
            description={tr!("Close your DM with {displayName}? You can reopen it any time.", displayName = display_name.clone())}
            primaryText={tr!("Close DM")}
            primaryVariant={ButtonVariant::Danger}
            onPrimary={close.clone()}
        />
    });
}
