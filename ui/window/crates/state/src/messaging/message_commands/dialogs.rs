// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/MessageCommands.tsx

use super::{remove, LOGGER};
use crate::app::active_instance_product_name::get_active_instance_product_name;
use crate::messaging::dm_action_error::show_dm_action_error_modal;
use crate::messaging::retry_after_utils::resolve_retry_after_whole_seconds;
use crate::messaging::tasks::spawn;
use crate::slots::{self, ConfirmAboutMessage, ErrorDialog, ReportMessage, Toast};
use crate::user::account_limit_utils::handle_account_limited_error;
use crate::permissions::permission::On;
use crate::{permission, runtime_config, Message};
use base::constants::api_error_codes::api_error_codes;
use base::constants::channel_constants::{message_states, message_types};
use base::{tr, Id, Permissions, Str};
use host::http::{Error, Kind};
use std::rc::Rc;

fn show_generic_error_modal(title: Str, message: Str) {
    slots::ERROR_DIALOG.call(ErrorDialog { title, message });
}

fn is_feature_disabled(error: &Error) -> bool {
    let disabled = error.status == 403 && error.has_code(api_error_codes::FEATURE_TEMPORARILY_DISABLED);
    if disabled {
        slots::FEATURE_TEMPORARILY_DISABLED.call(());
    }
    disabled
}

fn is_content_blocked(error: &Error) -> bool {
    let blocked = error.has_code(api_error_codes::CONTENT_BLOCKED);
    if blocked {
        // features/auth/components/ContentBlockedHandler.tsx, for a server of one's own
        show_generic_error_modal(
            tr!("Content blocked"),
            tr!("Your action could not be completed because it was flagged by our safety systems. If you believe this is a mistake, please contact the administrators of this instance."),
        );
    }
    blocked
}

pub(super) fn show_delete_failure_modal(error: &Error, message_id: Id) {
    if error.kind == Kind::Refused && error.status == 429 {
        show_generic_error_modal(tr!("You're deleting messages too quickly"), tr!("Wait a moment before deleting more messages."));
    } else if is_feature_disabled(error) {
    } else if error.status == 404 {
        LOGGER.debug(format!("Message {message_id} was already deleted (404 response)"));
    } else {
        show_generic_error_modal(tr!("That message couldn't be deleted"), tr!("Try deleting that message again."));
    }
}

/// Whether that was it; then the person has been told.
pub(super) fn show_published_edit_limit_modal(error: &Error) -> bool {
    let limited = error.has_code(api_error_codes::PUBLISHED_MESSAGE_EDIT_RATE_LIMITED);
    if limited {
        slots::PUBLISHED_MESSAGE_EDIT_LIMIT.call(resolve_retry_after_whole_seconds(error));
    }
    limited
}

pub(super) fn show_edit_failure_modal(error: &Error) {
    if handle_account_limited_error(error) || show_published_edit_limit_modal(error) {
        return;
    }
    if error.status == 429 {
        slots::MESSAGE_EDIT_TOO_QUICK.call(resolve_retry_after_whole_seconds(error));
        return;
    }
    if is_feature_disabled(error) || is_content_blocked(error) {
        return;
    }
    if error.has_code(api_error_codes::NEW_CONVERSATIONS_LIMITED) {
        return show_dm_action_error_modal(error);
    }
    show_generic_error_modal(tr!("Your message didn't update"), tr!("Try editing your message again."));
}

pub(super) fn show_crosspost_failure(error: &Error) {
    if handle_account_limited_error(error) {
        return;
    }
    if error.status == 429 && error.has_code(api_error_codes::MESSAGE_CROSSPOST_RATE_LIMITED) {
        slots::MESSAGE_CROSSPOST_LIMIT.call(resolve_retry_after_whole_seconds(error));
        return;
    }
    if error.has_code(api_error_codes::MESSAGE_ALREADY_CROSSPOSTED) {
        slots::TOAST.call(Toast { kind: "error", text: tr!("This message has already been published") });
        return;
    }
    if is_feature_disabled(error) || is_content_blocked(error) {
        return;
    }
    let explained = [api_error_codes::MESSAGE_NOT_CROSSPOSTABLE, api_error_codes::ANNOUNCEMENT_CHANNEL_REQUIRED];
    let api_message = error.message.clone().filter(|_| explained.iter().any(|code| error.has_code(code)));
    show_generic_error_modal(
        tr!("Couldn't publish this message"),
        api_message.unwrap_or_else(|| tr!("Something went wrong while publishing. Try again in a moment.")),
    );
}

/// `canReportMessage` of MessageActionUtils.ts
pub fn can_report_message(message: &Message) -> bool {
    message.state == message_states::SENT
        && !message.is_current_user_author()
        && !message.author.system
        && !message.is_crosspost_source_deleted()
        && matches!(message.kind, message_types::DEFAULT | message_types::REPLY)
}

/// `on_delete`: when the person says yes, before the server has answered.
pub fn show_delete_confirmation(message: &Rc<Message>, on_delete: Option<Rc<dyn Fn()>>, show_shift_bypass_confirmation_tip: bool) {
    let show_safety_team_report_toggle = rx::untracked(|| {
        can_report_message(message) && permission().can(Permissions::MANAGE_MESSAGES, On::either(Some(message.channel_id), None))
    });
    if show_safety_team_report_toggle {
        spawn(async {
            if let Err(error) = runtime_config().revalidate_discovery().await {
                LOGGER.warn(format!("Failed to refresh discovery for the delete confirmation: {error}"));
            }
        });
    }
    let (channel_id, message_id, reported) = (message.channel_id, message.id, message.clone());
    slots::CONFIRM_ABOUT_MESSAGE.call(ConfirmAboutMessage {
        title: tr!("Delete message"),
        description: if message.is_crossposted() {
            tr!("Delete this message? Can't be undone. This message is also removed from every community that follows this channel.")
        } else {
            tr!("Delete this message? Can't be undone.")
        },
        message: message.clone(),
        primary_text: tr!("Delete"),
        primary_variant: "danger",
        toggle_switch: show_safety_team_report_toggle.then(|| {
            tr!("Also report this message to the {productName} Safety Team", productName = get_active_instance_product_name())
        }),
        on_primary: Rc::new(move |also_report_to_safety_team| {
            let on_delete = on_delete.clone();
            let delete_message = move || {
                remove(channel_id, message_id);
                if let Some(on_delete) = &on_delete {
                    on_delete();
                }
            };
            if also_report_to_safety_team {
                slots::REPORT_MESSAGE.call(ReportMessage { message: reported.clone(), on_finish: Some(Rc::new(delete_message)) });
            } else {
                delete_message();
            }
        }),
        show_shift_bypass_confirmation_tip,
    });
}

pub fn confirm_published_message_edit(message: &Rc<Message>, submit: Rc<dyn Fn()>) {
    if !message.is_crossposted() {
        return submit();
    }
    slots::CONFIRM_ABOUT_MESSAGE.call(ConfirmAboutMessage {
        title: tr!("Edit published message?"),
        description: tr!(
            "Your changes go to every community that follows this channel, which can take a minute. Each published message allows 3 quick edits, then 1 every 20 minutes."
        ),
        message: message.clone(),
        primary_text: tr!("Save"),
        primary_variant: "primary",
        toggle_switch: None,
        on_primary: Rc::new(move |_| submit()),
        show_shift_bypass_confirmation_tip: false,
    });
}
