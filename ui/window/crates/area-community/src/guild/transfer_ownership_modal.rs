// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/TransferOwnershipModal.tsx

use crate::said;
use base::{tr, Id};
use css::TransferOwnershipModal as styles;
use host::log::Logger;
use icons::WarningIcon;
use shared::group_ownership_transfer_failed_modal::show_ownership_transfer_failed;
use state::guild::guild_commands;
use state::user::nickname_utils::get_nickname;
use state::User;
use std::rc::Rc;
use ui::commands::{modal_commands, toast_commands};
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

const LOGGER: Logger = Logger::new("TransferOwnershipModal");
const TRANSFER_CONFIRMATION_SECONDS: u32 = 10;

#[component]
pub fn TransferOwnershipModal(guild_id: Id, target_user: Rc<User>) -> Node {
    let is_transferring = use_state(|| false);
    let seconds = use_state(|| TRANSFER_CONFIRMATION_SECONDS);
    let left = seconds.get();
    use_effect(left, move || {
        let timer = (left > 0).then(|| Timer::after(1000, move || seconds.set(left - 1)));
        move || drop(timer)
    });
    let target = target_user.id;
    let name = with!((target_user) move || get_nickname(&target_user, Some(guild_id), None));
    let shown_name = name();
    let transfer = move || {
        is_transferring.set(true);
        view::spawn(with!((name) async move {
            match guild_commands::transfer_ownership(guild_id, target).await {
                Ok(()) => {
                    toast_commands::brief_success(tr!("Transferred ownership to {name}", name = name()));
                    modal_commands::pop();
                }
                Err(error) if error.is_aborted() => {}
                Err(error) => {
                    LOGGER.error(format!("Failed to transfer ownership: {error}"));
                    show_ownership_transfer_failed(name());
                }
            }
            is_transferring.set(false);
        }));
    };
    let warning = jsx!(<WarningIcon size={16} weight="fill" data-flx="guild.transfer-ownership-modal.warning-icon--2" />);
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="guild.transfer-ownership-modal.modal-root">
            <modal::Header title={tr!("Transfer community ownership")} data-flx="guild.transfer-ownership-modal.modal-header" />
            <modal::Content data-flx="guild.transfer-ownership-modal.modal-content">
                <modal::ContentLayout data-flx="guild.transfer-ownership-modal.modal-content-layout">
                    <div className={styles::warningBox} data-flx="guild.transfer-ownership-modal.warning-box">
                        <WarningIcon className={styles::warningIcon} size={20} weight="fill" data-flx="guild.transfer-ownership-modal.warning-icon" />
                        <modal::Description className={styles::warningText} data-flx="guild.transfer-ownership-modal.warning-text">
                            <Trans>"You are about to make "</Trans>
                            <strong data-flx="guild.transfer-ownership-modal.strong">{shown_name}</strong>
                            <Trans>" the owner of this community. Only they can give it back. You stay an administrator, and the community keeps running on the computer that hosts it now."</Trans>
                        </modal::Description>
                    </div>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="guild.transfer-ownership-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop} disabled={is_transferring.get()}
                    data-flx="guild.transfer-ownership-modal.button.pop">{said(tr!("Cancel"))}</Button>
                <Button variant={ButtonVariant::Danger} onClick={transfer} disabled={is_transferring.get() || left > 0} leftIcon={warning}
                    data-flx="guild.transfer-ownership-modal.button.transfer">
                    {if left > 0 { tr!("Transfer ownership ({secondsRemaining})", secondsRemaining = left) } else { tr!("Transfer ownership") }}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
