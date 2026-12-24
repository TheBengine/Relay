// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/utils/CreateDMModalUtils.tsx

use super::group_requests::block_if_account_limited;
use super::unaddable_recipients_confirm_modal::{UnaddableRecipient, UnaddableRecipientsConfirmModal};
use base::constants::account_tier_constants::tier_gated_actions;
use base::constants::api_error_codes::api_error_codes as codes;
use base::{tr, Id};
use host::http::Error;
use host::log::Logger;
use serde::Deserialize;
use state::channel::{group_dm_utils, private_channel_commands};
use state::messaging::channel_textarea_focus_utils::focus_channel_textarea_after_navigation;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands;
use state::slots::{self, DM_ACTION_ERROR};
use state::user::account_gates::{can_perform, AccountGateResult};
use state::{users, Channel, User};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::utils::{work, Work};
use view::prelude::*;

pub const DUPLICATE_GROUP_MODAL_KEY: &str = "create-dm-duplicate-group";
const UNADDABLE_RECIPIENTS_MODAL_KEY: &str = "create-dm-unaddable-recipients";
const LOGGER: Logger = Logger::new("CreateDMModalUtils");

#[derive(Deserialize)]
struct UnaddableRecipientsErrorPayload {
    unaddable_recipients: Vec<UnaddableRecipient>,
    addable_recipients: Vec<Id>,
}

fn unaddable_recipients_of(error: &Error) -> Option<UnaddableRecipientsErrorPayload> {
    let body = error.body.as_ref().filter(|_| error.has_code(codes::GROUP_DM_RECIPIENTS_NOT_ADDABLE))?;
    UnaddableRecipientsErrorPayload::deserialize(body).ok()
}

/// What keeps this account from opening conversations; `None` when nothing does.
pub fn get_create_dm_restriction(user: Option<&User>) -> Option<AccountGateResult> {
    Some(can_perform(user, tier_gated_actions::DIRECT_MESSAGE_OPEN, false)).filter(|gate| !gate.allowed)
}

#[component]
pub fn CreateDMRestrictionSlate(restriction: AccountGateResult) -> Node {
    jsx! {
        <div data-flx="channel.create-dm-modal-utils.create-dm-restriction-slate.div">{slots::ACCOUNT_GATE.call(restriction)}</div>
    }
}

/// Groups that have these people already, and the people.
pub type Duplicates = (Vec<Rc<Channel>>, Vec<Id>);

#[derive(Clone, Copy)]
pub struct CreateDMModalLogic {
    selected: State<Vec<Id>>,
    is_creating: State<bool>,
    pub search_query: State<Str>,
    duplicate_exclude_channel_id: Option<Id>,
}

pub fn use_create_dm_modal_logic(initial_selected_user_ids: Vec<Id>, duplicate_exclude_channel_id: Option<Id>) -> CreateDMModalLogic {
    CreateDMModalLogic {
        selected: use_state(move || initial_selected_user_ids),
        is_creating: use_state(|| false),
        search_query: use_state(Str::default),
        duplicate_exclude_channel_id,
    }
}

impl CreateDMModalLogic {
    pub fn selected_user_ids(self) -> Vec<Id> {
        self.selected.get()
    }
    pub fn is_creating(self) -> bool {
        self.is_creating.get()
    }
    pub fn restriction(self) -> Option<AccountGateResult> {
        get_create_dm_restriction(users().get_current_user().as_deref())
    }
    pub fn button_text(self) -> Str {
        if self.selected.with(Vec::len) == 1 {
            tr!("Create DM")
        } else {
            tr!("Create group DM")
        }
    }

    pub fn toggle(self, user_id: Id) {
        self.selected.update(|selected| match selected.iter().position(|id| *id == user_id) {
            Some(at) => drop(selected.remove(at)),
            None => selected.push(user_id),
        });
    }

    /// Answers when there are such groups already: then it is asked first.
    pub fn create(self) -> Option<Duplicates> {
        let (selected, blocked) = rx::untracked(|| (self.selected.get(), self.is_creating.get() || self.restriction().is_some()));
        if blocked {
            return None;
        }
        if selected.len() > 1 {
            let same = rx::untracked(|| group_dm_utils::get_duplicate_group_dm_channels(&selected, self.duplicate_exclude_channel_id));
            if !same.is_empty() {
                return Some((same, selected));
            }
        }
        view::spawn(self.create_channel(selected));
        None
    }

    pub fn create_channel(self, user_ids: Vec<Id>) -> Work {
        work(async move {
            if rx::untracked(|| self.restriction()).is_some() || (user_ids.len() != 1 && block_if_account_limited()) {
                return;
            }
            self.is_creating.set(true);
            let made = match &user_ids[..] {
                [user] => private_channel_commands::create(*user).await,
                people => private_channel_commands::create_group_dm(people).await,
            };
            rx::batch(|| match made {
                Ok(channel) => {
                    modal_commands::pop_with_key(UNADDABLE_RECIPIENTS_MODAL_KEY);
                    modal_commands::pop_with_key(DUPLICATE_GROUP_MODAL_KEY);
                    modal_commands::pop();
                    navigation_commands::select_channel(Some(Id::ME), Some(channel.id), None, NavigationMode::Push);
                    focus_channel_textarea_after_navigation(channel.id);
                }
                Err(error) => self.creating_failed(error),
            });
            self.is_creating.set(false);
        })
    }

    fn creating_failed(self, error: Error) {
        let Some(refused) = unaddable_recipients_of(&error) else {
            LOGGER.error(format!("Failed to create DM: {error}"));
            return DM_ACTION_ERROR.call(error);
        };
        self.selected.update(|selected| selected.retain(|id| !refused.unaddable_recipients.iter().any(|one| one.user_id == *id)));
        modal_commands::pop_with_key(DUPLICATE_GROUP_MODAL_KEY);
        let (unaddable, addable) = (refused.unaddable_recipients, refused.addable_recipients);
        let count = addable.len();
        let confirm = Callback::new(move |()| self.create_channel(addable.clone()));
        let window = move || jsx! {
            <UnaddableRecipientsConfirmModal unaddableRecipients={unaddable.clone()} addableCount={count} onConfirm={confirm.clone()} />
        };
        modal_commands::push_with_key(window, UNADDABLE_RECIPIENTS_MODAL_KEY);
    }
}
