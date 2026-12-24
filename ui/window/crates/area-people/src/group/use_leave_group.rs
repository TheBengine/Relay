// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/hooks/useLeaveGroup.tsx

use super::close_dm_confirmation::leave_page_of;
use shared::leave_confirm_modal::{LeaveConfirmModal, Leaving};
use base::{tr, Id};
use state::channel::channel_commands::{self, RemoveChannelOptions};
use state::slots::ErrorDialog;
use ui::commands::modal_commands;
use ui::components::form::Switch;
use view::prelude::*;

#[component]
fn LeaveGroupModal(channel_id: Id) -> Node {
    let silent = use_state(|| false);
    let leave = move |()| -> Leaving {
        Box::pin(async move {
            channel_commands::remove(channel_id, silent.get(), RemoveChannelOptions::default()).await?;
            leave_page_of(channel_id);
            Ok(())
        })
    };
    let switch = jsx! {
        <Switch label={tr!("Leave silently")} description={tr!("Skip the system leave notice. Nobody gets pinged.")}
            value={silent.get()} onChange={move |on| silent.set(on)} data-flx="guild.use-leave-group.leave-group-modal.switch.set-silent" />
    };
    let failed = |()| ErrorDialog { title: tr!("Couldn't leave group"), message: tr!("Try again in a moment.") };
    jsx! {
        <LeaveConfirmModal title={tr!("Leave group")} body={tr!("Leave this group? You won't see its messages any more.")} extraSwitches={switch}
            onLeave={Callback::new(leave)} errorModal={Callback::new(failed)} toastText={tr!("Left group")}
            data-flx="guild.use-leave-group.leave-group-modal.modal-root" />
    }
}

/// Asks first, then leaves.
pub fn leave_group(channel_id: Id) {
    modal_commands::push(move || jsx! { <LeaveGroupModal channelId={channel_id} /> });
}
