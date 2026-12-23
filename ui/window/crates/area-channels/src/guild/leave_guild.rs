// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/hooks/useLeaveGuild.tsx. Every community here is one of Relay's

use base::Id;
use shared::leave_confirm_modal::LeaveConfirmModal;
use state::guild::guild_commands;
use state::navigation::{router_utils, routes};
use state::relay::relay_guild_admin::relay_leave;
use state::slots::ErrorDialog;
use state::{guilds, selected_guild};
use std::future::Future;
use std::pin::Pin;
use ui::commands::modal_commands;
use view::prelude::*;

#[component]
fn LeaveGuildModal(guild: Id) -> Node {
    let name = guilds().get_guild(guild).map(|guild| guild.name.clone()).unwrap_or_default();
    let on_leave = Callback::new(move |()| -> Pin<Box<dyn Future<Output = Result<(), host::http::Error>>>> {
        Box::pin(async move {
            let was_selected = rx::untracked(|| selected_guild().selected_guild_id()) == Some(guild);
            guild_commands::leave(guild, false).await?;
            if was_selected {
                router_utils::transition_to(routes::ME);
            }
            Ok(())
        })
    });
    let failed = |()| ErrorDialog { title: relay_leave::FAILED_TITLE.into(), message: relay_leave::FAILED_BODY.into() };
    jsx! {
        <LeaveConfirmModal title={relay_leave::title(&name)} body={jsx! { <>{relay_leave::BODY}</> }}
            confirmLabel={Str::from(relay_leave::MENU)} onLeave={on_leave} errorModal={Callback::new(failed)}
            toastText={relay_leave::TOAST} data-flx="guild.use-leave-guild.leave-guild-modal.modal-root" />
    }
}

pub fn leave_guild(guild: Id) {
    modal_commands::push(move || jsx! { <LeaveGuildModal guild={guild} /> });
}
