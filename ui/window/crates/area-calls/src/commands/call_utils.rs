// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/utils/CallUtils.tsx and PrivateCallMenuUtils.ts

// Without calls from window to window. A private call in Relay always rings.

use super::call_commands::{check_call_eligibility, start_call};
use base::{tr, Id};
use host::log::Logger;
use ::state::{call_state, channels, private_channel_commands};
use ui::commands::modal_commands::{modal, push};
use ui::commands::toast_commands::create_toast;
use ui::dialogs::alerts::show_dm_action_error_modal;
use ui::dialogs::{ConfirmModal, GenericErrorModal};
use ui::overlay::toast::{ToastProps, ToastType};
use ui::utils::work;
use ui_base::accessibility::accessibility;
use view::prelude::*;

const LOGGER: Logger = Logger::new("CallUtils");

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CallKind {
    #[default]
    Voice,
    Video,
}

async fn check_and_start_call(channel: Id, silent: bool) {
    match check_call_eligibility(channel).await {
        Ok(answer) if !answer.ringable => push(modal(|| {
            jsx! { <GenericErrorModal title={tr!("NOT_RINGABLE_TITLE")} message={tr!("NOT_RINGABLE_BODY")} /> }
        })),
        Ok(_) => {
            start_call(channel, silent);
            if silent {
                create_toast(ToastProps { kind: ToastType::Info, children: tr!("Call started without ringing").into(), ..Default::default() });
            }
        }
        Err(error) => LOGGER.error(format!("could not ask whether the call can ring: {error}")),
    }
}

pub fn request_start_call(channel: Id, silent: bool, kind: CallKind) {
    if silent || !rx::untracked(|| accessibility().confirm_before_starting_calls()) {
        view::spawn(check_and_start_call(channel, silent));
        return;
    }
    push(modal(move || {
        let (title, question) = match kind {
            CallKind::Video => (tr!("Start video call"), tr!("Start a video call?")),
            CallKind::Voice => (tr!("Start voice call"), tr!("Start a voice call?")),
        };
        jsx! {
            <ConfirmModal title={title} description={question} primaryText={title}
                onPrimary={move |_: bool| work(check_and_start_call(channel, false))} />
        }
    }));
}

pub fn start_call_with_user(user: Id, silent: bool, kind: CallKind) {
    view::spawn(async move {
        match private_channel_commands::ensure_dm_channel(user).await {
            Ok(channel) => request_start_call(channel, silent, kind),
            Err(error) => show_dm_action_error_modal(error.code.as_deref(), error.message.clone()),
        }
    });
}

/// Is this person in the call of a direct message? Followed while drawing.
pub fn is_user_in_private_call(channel: Id, user: Id) -> bool {
    let is_private = channels().get_channel(channel).is_some_and(|channel| channel.is_private());
    is_private
        && call_state().get_call(channel).is_some_and(|call| call.participants.contains(&user) || call_state().get_participants(channel).contains(&user))
}
