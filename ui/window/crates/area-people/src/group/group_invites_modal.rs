// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/GroupInvitesModal.tsx

use super::group_requests::{list_invites, remove_invite, show_generic_error_modal, show_generic_error_modal_later, toast_success};
use base::wire::Invite;
use base::{tr, Id};
use css::GroupInvitesModal as styles;
use host::log::Logger;
use shared::confirm_modal::{ConfirmModal, Work};
use state::slots::{self, InviteListPart};
use state::{channels, users};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::spinner::Spinner;
use ui::dialogs::modal;
use ui::{Scroller, Trans};
use view::prelude::*;

const LOGGER: Logger = Logger::new("GroupInvitesModal");

#[derive(Clone, Copy, PartialEq)]
enum FetchStatus {
    Idle,
    Pending,
    Success,
    Error,
}

async fn load_invites(channel_id: Id, invites: State<Vec<Rc<Invite>>>, status: State<FetchStatus>) {
    status.set(FetchStatus::Pending);
    match list_invites(channel_id).await {
        Ok(found) => rx::batch(|| {
            invites.set(found.into_iter().map(Rc::new).collect());
            status.set(FetchStatus::Success);
        }),
        Err(error) => {
            LOGGER.error(format!("Failed to load invites: {error}"));
            status.set(FetchStatus::Error);
            show_generic_error_modal(tr!("Couldn't load invites"), tr!("Try again in a moment."));
        }
    }
}

#[component]
pub fn GroupInvitesModal(channel_id: Id) -> Node {
    let is_owner = channels().get_channel(channel_id).is_some_and(|channel| channel.owner_id == users().current_user_id());
    let invites = use_state(Vec::<Rc<Invite>>::new);
    let status = use_state(|| FetchStatus::Idle);
    let show_created = use_state(|| false);
    use_effect((status.get(), is_owner), move || {
        if is_owner && status.get() == FetchStatus::Idle {
            view::spawn(load_invites(channel_id, invites, status));
        }
    });
    let revoke = Callback::new(move |code: Str| {
        let run = Callback::new(move |_: bool| -> Option<Work> {
            let code = code.clone();
            Some(Box::pin(async move {
                match remove_invite(&code).await {
                    Ok(()) => {
                        toast_success(tr!("Invite revoked"));
                        load_invites(channel_id, invites, status).await;
                    }
                    Err(error) => {
                        LOGGER.error(format!("Failed to revoke invite: {error}"));
                        show_generic_error_modal_later(tr!("Couldn't revoke invite"), tr!("The link may still work. Try again in a moment."));
                    }
                }
                true
            }))
        });
        modal_commands::push(move || jsx! {
            <ConfirmModal title={tr!("Revoke invite")} description={tr!("Revoke this invite? Can't be undone.")} primaryText={tr!("Revoke")}
                onPrimary={run.clone()} />
        });
    });
    if !is_owner {
        return jsx! {
            <modal::Root className={styles::modalRoot} data-flx="channel.group-invites-modal.modal-root">
                <modal::Header title={tr!("Group invites")} data-flx="channel.group-invites-modal.modal-header" />
                <modal::Content data-flx="channel.group-invites-modal.modal-content">
                    <div className={styles::container} data-flx="channel.group-invites-modal.container">
                        <div className={styles::errorBox} data-flx="channel.group-invites-modal.error-box">
                            <p className={styles::errorText} data-flx="channel.group-invites-modal.error-text">
                                <Trans>{tr!("Only the group owner can manage invites.")}</Trans>
                            </p>
                        </div>
                    </div>
                </modal::Content>
            </modal::Root>
        };
    }
    let show_created_date = show_created.get();
    let invites = invites.get();
    let shown = match status.get() {
        FetchStatus::Idle => Node::Empty,
        FetchStatus::Pending => jsx! {
            <div className={styles::spinnerContainer} data-flx="channel.group-invites-modal.spinner-container"><Spinner /></div>
        },
        FetchStatus::Error => jsx! {
            <div className={styles::errorBox} data-flx="channel.group-invites-modal.error-box--2">
                <p className={styles::errorText} data-flx="channel.group-invites-modal.error-text--2">
                    <Trans>{tr!("Failed to load invites. Try again.")}</Trans>
                </p>
            </div>
        },
        FetchStatus::Success if invites.is_empty() => jsx! {
            <div className={styles::stateBox} data-flx="channel.group-invites-modal.state-box">
                <p className={styles::stateText} data-flx="channel.group-invites-modal.state-text"><Trans>{tr!("No invites created")}</Trans></p>
            </div>
        },
        FetchStatus::Success => {
            let items: Vec<Node> = invites
                .iter()
                .map(|invite| {
                    let part = InviteListPart::Item { invite: invite.clone(), show_channel: false, show_created: show_created_date, on_revoke: revoke.clone() };
                    Node::keyed_fragment(Some(invite.code.clone()), vec![slots::INVITE_LIST_PART.call(part)])
                })
                .collect();
            jsx! {
                <div className={styles::invitesWrapper} data-flx="channel.group-invites-modal.invites-wrapper">
                    {slots::INVITE_LIST_PART.call(InviteListPart::DateToggle {
                        show_created: show_created_date,
                        on_toggle: Callback::new(move |on| show_created.set(on)),
                    })}
                    <div className={styles::invitesList} data-flx="channel.group-invites-modal.invites-list">
                        <Scroller className={styles::scroller} key="group-invites-scroller" data-flx="channel.group-invites-modal.scroller">
                            {slots::INVITE_LIST_PART.call(InviteListPart::Header { show_channel: false, show_created: show_created_date })}
                            <div className={styles::inviteItems} data-flx="channel.group-invites-modal.invite-items">{items}</div>
                        </Scroller>
                    </div>
                </div>
            }
        }
    };
    jsx! {
        <modal::Root className={styles::modalRoot} data-flx="channel.group-invites-modal.modal-root--2">
            <modal::Header title={tr!("Group invites")} data-flx="channel.group-invites-modal.modal-header--2" />
            <modal::Content data-flx="channel.group-invites-modal.modal-content--2">
                <div className={styles::container} data-flx="channel.group-invites-modal.container--2">{shown}</div>
            </modal::Content>
        </modal::Root>
    }
}
