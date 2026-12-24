// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/GuildDeleteModal.tsx

use crate::said;
use base::{tr, Id};
use state::guild::guild_commands;
use state::guild::guild_community_utils::is_stock_community_guild;
use ui::commands::{modal_commands, toast_commands};
use ui::components::form::push_api_error_modal;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

#[component]
pub fn GuildDeleteModal(guild_id: Id) -> Node {
    let is_submitting = use_state(|| false);
    let confirm = move || {
        if is_stock_community_guild(guild_id) {
            return;
        }
        is_submitting.set(true);
        view::spawn(async move {
            match guild_commands::remove(guild_id).await {
                Ok(()) => {
                    modal_commands::pop();
                    toast_commands::brief_success(tr!("Community deleted"));
                }
                Err(error) => push_api_error_modal(&error, None),
            }
            is_submitting.set(false);
        });
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="guild.guild-delete-modal.modal-root">
            <modal::Header title={tr!("Delete community")} data-flx="guild.guild-delete-modal.modal-header" />
            <modal::Content data-flx="guild.guild-delete-modal.modal-content">
                <modal::ContentLayout data-flx="guild.guild-delete-modal.modal-content-layout">
                    <modal::Description data-flx="guild.guild-delete-modal.modal-description">
                        {said(tr!("Are you sure you want to delete this community? This action cannot be undone. All channels, messages, and settings will be permanently deleted."))}
                    </modal::Description>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="guild.guild-delete-modal.modal-footer">
                <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="guild.guild-delete-modal.button.pop">
                    {said(tr!("I changed my mind"))}
                </Button>
                <Button onClick={confirm} submitting={is_submitting.get()} variant={ButtonVariant::Danger} data-flx="guild.guild-delete-modal.button.confirm">
                    {said(tr!("Delete community"))}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
