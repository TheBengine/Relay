// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/ChannelDeleteModal.tsx and channel/utils/ChannelDeleteModalUtils.ts

use crate::said;
use base::{texts, tr, Id};
use state::channel::channel_commands;
use state::channels;
use ui::commands::{modal_commands, toast_commands};
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

#[component]
pub fn ChannelDeleteModal(channel_id: Id) -> Node {
    let is_submitting = use_state(|| false);
    let Some(channel) = channels().get_channel(channel_id) else { return Node::Empty };
    let is_category = channel.is_guild_category();
    let submit = move || {
        is_submitting.set(true);
        view::spawn(async move {
            // What goes wrong is told by the command itself.
            if channel_commands::remove(channel_id, false, Default::default()).await.is_ok() {
                modal_commands::pop_all();
                toast_commands::brief_success(if is_category { tr!("Category deleted") } else { texts::CHANNEL_DELETED.into() });
            }
            is_submitting.set(false);
        });
    };
    let title = if is_category { tr!("Delete category") } else { tr!("Delete channel") };
    let name_flx = if is_category { "channel.channel-delete-modal.strong" } else { "channel.channel-delete-modal.strong--2" };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="channel.channel-delete-modal.modal-root">
            <modal::Header title={&title} data-flx="channel.channel-delete-modal.modal-header" />
            <modal::Content data-flx="channel.channel-delete-modal.modal-content">
                <modal::ContentLayout data-flx="channel.channel-delete-modal.modal-content-layout">
                    <modal::Description data-flx="channel.channel-delete-modal.modal-description">
                        {said("Are you sure you want to delete ")}
                        <strong data-flx={name_flx}>{said(channel.name.clone().unwrap_or_default())}</strong>
                        {said("? This cannot be undone.")}
                    </modal::Description>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="channel.channel-delete-modal.modal-footer">
                <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="channel.channel-delete-modal.button.pop">
                    {said(texts::CANCEL)}
                </Button>
                <Button onClick={submit} submitting={is_submitting.get()} variant={ButtonVariant::Danger} data-flx="channel.channel-delete-modal.button.submit">
                    {title}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
