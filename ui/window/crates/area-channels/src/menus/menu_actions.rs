// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the menus of channels and categories share.

use base::{tr, Id, Str};
use ui::dialogs::alerts::{show_channel_delete_failed_modal, DeleteSubject};
use ui::dialogs::ConfirmModal;
use state::channel::channel_commands;
use state::slots::{self, Toast};
use ui::commands::modal_commands;
use ui::utils::{work, Work};
use ui::ButtonVariant;
use view::prelude::*;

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
