// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/modals/GroupInvitationsModal.tsx

use crate::relay::components::relay_controls::{FieldError, Note};
use crate::relay::state::relay_group_invitations::{relay_group_invitations, GroupInvitation};
use base::tr;
use css::RelaySettings as styles;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

/// Accept or decline invitations to groups of the Friends service.
#[component]
pub fn GroupInvitationsModal() -> Node {
    let store = relay_group_invitations();
    let list = store.list();
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="relay.group-invitations.root">
            <modal::Header title={jsx! { <Trans>"Group invitations"</Trans> }} />
            <modal::Content>
                <modal::ContentLayout>
                    <div className={styles::stack}>
                        {list.is_empty().then(|| jsx! { <Note><Trans>"No invitations right now."</Trans></Note> })}
                        {list.iter().map(invitation).collect::<Vec<_>>()}
                        <FieldError error={store.error()} />
                    </div>
                </modal::ContentLayout>
            </modal::Content>
        </modal::Root>
    }
}

fn invitation(invitation: &GroupInvitation) -> Node {
    let store = relay_group_invitations();
    let channel = invitation.channel_id.clone();
    let busy = store.is_answering(&channel);
    let from = invitation.inviter.name();
    let key = channel.clone();
    jsx! {
        <div key={key} className={styles::card} data-flx="relay.group-invitations.item">
            <div className={styles::cardTitle}>{invitation.name.clone()}</div>
            <Note><Trans>{tr!("Invited by {from}", from)}</Trans></Note>
            <div className={styles::row}>
                <Button small submitting={busy} onClick={with!((channel) move || store.answer(channel.clone(), true))}>
                    <Trans>"Join group"</Trans>
                </Button>
                <Button small variant={ButtonVariant::Secondary} disabled={busy} onClick={move || store.answer(channel.clone(), false)}>
                    <Trans>"Decline"</Trans>
                </Button>
            </div>
        </div>
    }
}
