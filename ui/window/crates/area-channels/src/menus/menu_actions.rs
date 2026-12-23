// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/utils/ThreadViewUtils.ts `getUnreadThreadIds`, and what the menus of channels and categories share

use base::{tr, Id, Str};
use ui::dialogs::alerts::{show_channel_delete_failed_modal, DeleteSubject};
use ui::dialogs::ConfirmModal;
use state::channel::channel_commands;
use state::slots::{self, Toast};
use state::threads::channel_threads::channel_threads;
use state::{read_states, thread_guilds, thread_memberships};
use ui::commands::modal_commands;
use ui::utils::{work, Work};
use ui::ButtonVariant;
use view::prelude::*;

pub fn get_unread_thread_ids(guild: Id) -> Vec<Id> {
    if !thread_guilds().is_active(Some(guild)) {
        return Vec::new();
    }
    let is_unread = |thread: &Id| {
        thread_memberships().is_member(*thread) && read_states().has_unread(*thread) || read_states().get_mention_count(*thread) > 0
    };
    channel_threads().get_guild_thread_ids(guild).iter().copied().filter(is_unread).collect()
}

/// Asks, deletes, and says how it went.
pub fn delete_channel(channel: Id, description: Str, subject: DeleteSubject) {
    let (title, toast) = match subject {
        DeleteSubject::Category => (tr!("Delete category"), tr!("Category deleted")),
        DeleteSubject::Channel => (tr!("Delete channel"), tr!("Channel deleted")),
    };
    let delete = Callback::new(move |_: bool| -> Work {
        let toast = toast.clone();
        work(async move {
            match channel_commands::remove(channel, false, Default::default()).await {
                Ok(()) => slots::TOAST.call(Toast { kind: "success", text: toast }),
                Err(error) => show_channel_delete_failed_modal(error.code.as_deref(), subject),
            }
        })
    });
    modal_commands::push(move || jsx! {
        <ConfirmModal title={&title} description={&description} primaryText={&title} primaryVariant={ButtonVariant::Danger} onPrimary={delete.clone()} />
    });
}
