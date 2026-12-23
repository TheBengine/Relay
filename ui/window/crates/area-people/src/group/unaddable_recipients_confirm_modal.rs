// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/UnaddableRecipientsConfirmModal.tsx

use base::{tr, Id};
use serde::Deserialize;
use shared::confirm_modal::{self, ConfirmModal};
use state::users;
use ui::utils::Work;
use ui::Trans;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnaddableRecipientReason {
    UnknownUser,
    Blocked,
    NotFriends,
    GroupDmAddDisabled,
    #[serde(other)]
    Other,
}

#[derive(Clone, PartialEq, Debug, Deserialize)]
pub struct UnaddableRecipient {
    pub user_id: Id,
    pub reason: UnaddableRecipientReason,
}

fn reason_label(reason: UnaddableRecipientReason) -> Str {
    match reason {
        UnaddableRecipientReason::UnknownUser => tr!("User not found"),
        UnaddableRecipientReason::Blocked => tr!("You can't message this user"),
        UnaddableRecipientReason::NotFriends => tr!("Not on your friends list"),
        UnaddableRecipientReason::GroupDmAddDisabled => tr!("Doesn't allow being added to group DMs"),
        UnaddableRecipientReason::Other => Str::default(),
    }
}

/// What `onPrimary` of a `ConfirmModal` with `disableAutoDismiss` is here.
pub fn confirmed(on_confirm: Callback<(), Work>) -> Callback<bool, Option<confirm_modal::Work>> {
    Callback::new(move |_: bool| -> Option<confirm_modal::Work> {
        let work = on_confirm.call(());
        Some(Box::pin(async move {
            work.await;
            false
        }))
    })
}

#[component]
pub fn UnaddableRecipientsConfirmModal(unaddable_recipients: Vec<UnaddableRecipient>, addable_count: usize, on_confirm: Callback<(), Work>) -> Node {
    let rows: Vec<Node> = unaddable_recipients
        .iter()
        .map(|UnaddableRecipient { user_id, reason }| {
            let name = users().get_user(*user_id).map_or_else(|| user_id.to_string().into(), |user| user.display_name());
            jsx! {
                <li key={*user_id} data-flx="channel.unaddable-recipients-confirm-modal.li">
                    <strong data-flx="channel.unaddable-recipients-confirm-modal.strong"><Trans>{name}</Trans></strong>
                    <span data-flx="channel.unaddable-recipients-confirm-modal.span"><Trans>": "{reason_label(*reason)}</Trans></span>
                </li>
            }
        })
        .collect();
    let question = if addable_count > 0 {
        let people = if addable_count == 1 { tr!("1 recipient") } else { tr!("{count} recipients", count = addable_count) };
        jsx! {
            <p data-flx="channel.unaddable-recipients-confirm-modal.p--2">
                <Trans>{tr!("Create the group DM with the remaining {recipients} and skip the others?", recipients = people)}</Trans>
            </p>
        }
    } else {
        jsx! {
            <p data-flx="channel.unaddable-recipients-confirm-modal.p--3">
                <Trans>{tr!("No remaining recipients to create a group DM with.")}</Trans>
            </p>
        }
    };
    let description = jsx! {
        <>
            <p data-flx="channel.unaddable-recipients-confirm-modal.p">
                <Trans>{tr!("The following people can't be added to this group DM:")}</Trans>
            </p>
            <ul data-flx="channel.unaddable-recipients-confirm-modal.ul">{rows}</ul>
            {question}
        </>
    };
    if addable_count == 0 {
        return jsx! { <ConfirmModal title={tr!("Some users can't be added")} description={description} /> };
    }
    jsx! {
        <ConfirmModal
            title={tr!("Some users can't be added")}
            description={description}
            primaryText={tr!("Create without them")}
            secondaryText={tr!("Cancel")}
            onPrimary={confirmed(on_confirm)}
            disableAutoDismiss={true}
        />
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_reasons() {
        let read = |text: &str| serde_json::from_str::<UnaddableRecipient>(text).map(|one| one.reason).ok();
        assert_eq!(read(r#"{"user_id":"5","reason":"group_dm_add_disabled"}"#), Some(UnaddableRecipientReason::GroupDmAddDisabled));
        assert_eq!(read(r#"{"user_id":"5","reason":"something_new"}"#), Some(UnaddableRecipientReason::Other));
    }
}
