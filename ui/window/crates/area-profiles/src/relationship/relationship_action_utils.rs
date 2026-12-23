// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/utils/RelationshipActionUtils.tsx, without what only the staff of a public instance may do

use super::relationship_error_modal_utils::*;
use base::{tr, Id};
use state::relationship::relationship_commands;
use state::user::nickname_utils::get_nickname;
use state::User;
use std::future::Future;
use ui::commands::modal_commands::{self, modal};
use ui::commands::toast_commands;
use ui::dialogs::ConfirmModal;
use ui::utils::work;
use ui::ButtonVariant;
use view::prelude::*;

#[derive(Clone, Copy, Default)]
pub struct Confirmation {
    /// Shift was held (`shouldBypassRelationshipConfirmation`): it is done at once.
    pub bypass_confirm: bool,
    pub show_shift_bypass_confirmation_tip: bool,
}
impl Confirmation {
    /// As every menu and button asks.
    pub fn after(shift: bool) -> Self {
        Self { bypass_confirm: shift, show_shift_bypass_confirmation_tip: true }
    }
}

pub async fn send_friend_request(user_id: Id) {
    match relationship_commands::send_friend_request(user_id, false).await {
        Ok(()) => {
            toast_commands::success(tr!("Friend request sent"));
        }
        Err(error) => show_send_friend_request_error_modal(&error),
    }
}

struct Question {
    title: Str,
    description: Str,
    primary_text: Str,
    primary_variant: ButtonVariant,
}

fn ask<F: Future<Output = ()> + 'static>(question: Question, options: Confirmation, run: impl Fn() -> F + Clone + 'static) {
    if options.bypass_confirm {
        view::spawn(run());
        return;
    }
    let Question { title, description, primary_text, primary_variant } = question;
    modal_commands::push(modal(move || jsx! {
        <ConfirmModal
            title={&title}
            description={&description}
            primaryText={&primary_text}
            primaryVariant={primary_variant}
            onPrimary={with!((run) move |_: bool| work(run()))}
            showShiftBypassConfirmationTip={options.show_shift_bypass_confirmation_tip}
        />
    }));
}

fn name_of(user: &User) -> Str {
    untracked(|| get_nickname(user, None, None))
}

async fn accept_friend_request(user_id: Id) {
    if let Err(error) = relationship_commands::accept_friend_request(user_id).await {
        show_accept_friend_request_error_modal(&error);
    }
}

pub fn show_accept_friend_request_confirmation(user: &User, options: Confirmation) {
    let user_id = user.id;
    let question = Question {
        title: tr!("Accept friend request"),
        description: tr!("Accept the friend request from {userName}?", userName = name_of(user)),
        primary_text: tr!("Accept"),
        primary_variant: ButtonVariant::Primary,
    };
    ask(question, options, move || accept_friend_request(user_id));
}

pub async fn cancel_friend_request(user_id: Id) {
    if let Err(error) = relationship_commands::remove_relationship(user_id).await {
        show_cancel_friend_request_error_modal(&error);
    }
}

async fn remove_friend(user_id: Id) {
    if let Err(error) = relationship_commands::remove_relationship(user_id).await {
        show_remove_friend_error_modal(&error);
    }
}

pub fn show_remove_friend_confirmation(user: &User, options: Confirmation) {
    let user_id = user.id;
    let question = Question {
        title: tr!("Remove friend"),
        description: tr!("Remove {userName} from your friends?", userName = name_of(user)),
        primary_text: tr!("Remove friend"),
        primary_variant: ButtonVariant::Danger,
    };
    ask(question, options, move || remove_friend(user_id));
}

async fn block_user(user_id: Id) {
    if let Err(error) = relationship_commands::block_user(user_id).await {
        show_block_user_error_modal(&error);
    }
}

pub fn show_block_user_confirmation(user: &User, options: Confirmation) {
    let user_id = user.id;
    let question = Question {
        title: tr!("Block user"),
        description: tr!("Block {userName}? They won't be able to message or friend you.", userName = name_of(user)),
        primary_text: tr!("Block"),
        primary_variant: ButtonVariant::Danger,
    };
    ask(question, options, move || block_user(user_id));
}

pub async fn unblock_user(user_id: Id) {
    if let Err(error) = relationship_commands::remove_relationship(user_id).await {
        show_unblock_user_error_modal(&error);
    }
}

pub fn show_unblock_user_confirmation(user: &User, options: Confirmation) {
    let user_id = user.id;
    let question = Question {
        title: tr!("Unblock user"),
        description: tr!("Unblock {userName}?", userName = name_of(user)),
        primary_text: tr!("Unblock"),
        primary_variant: ButtonVariant::Primary,
    };
    ask(question, options, move || unblock_user(user_id));
}

pub async fn ignore_friend_request(user_id: Id) {
    if let Err(error) = relationship_commands::remove_relationship(user_id).await {
        show_ignore_friend_request_error_modal(&error);
    }
}
