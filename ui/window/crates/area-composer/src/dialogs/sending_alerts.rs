// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/alerts/{MessageSendFailedModal,MessageSendTooQuickModal,
// MessageEditTooQuickModal,PublishedMessageEditLimitModal,MessageCrosspostLimitModal}.tsx,
// slowmode/components/alerts/SlowmodeRateLimitedModal.tsx and moderation/components/alerts/MatureContentRejectedModal.tsx

use base::constants::channel_constants::channel_types;
use base::{tr, Id};
use state::slots::{MessageSendFailed, MessageSendTooQuick};
use state::user::settings_utils::settings_constants::format_user_settings_path;
use state::channels;
use ui::commands::modal_commands;
use ui::dialogs::alerts::{show_generic_error_modal, RateLimitedConfirmModal};
use view::prelude::*;

type Describe = fn(Option<Str>) -> Str;

fn show_rate_limited(title: Str, retry_after: Option<f64>, describe: Option<Describe>, key: Option<Str>) {
    let describe = describe.map(Callback::<Option<Str>, Str>::new);
    let window = move || {
        jsx! { <RateLimitedConfirmModal title={title.clone()} retry_after={retry_after} describe={describe.clone()} /> }
    };
    match key {
        Some(key) => modal_commands::push_with_key(window, key),
        None => modal_commands::push(window),
    }
}

pub fn show_message_send_too_quick(asked: MessageSendTooQuick) {
    show_rate_limited(tr!("You're sending messages too quickly"), asked.retry_after, None, asked.key);
}

pub fn show_message_edit_too_quick(retry_after: Option<f64>) {
    show_rate_limited(tr!("You're editing messages too quickly"), retry_after, None, None);
}

pub fn show_published_message_edit_limit(retry_after: Option<f64>) {
    let describe = |duration: Option<Str>| match duration {
        Some(duration) => {
            tr!("Each published message allows 3 quick edits, then 1 every 20 minutes. Try again in {duration}.", duration = &duration)
        }
        None => tr!("Each published message allows 3 quick edits, then 1 every 20 minutes. Try again later."),
    };
    show_rate_limited(tr!("This message is at its editing limit"), retry_after, Some(describe), None);
}

pub fn show_message_crosspost_limit(retry_after: Option<f64>) {
    let describe = |duration: Option<Str>| match duration {
        Some(duration) => tr!(
            "This channel can publish 10 messages in a row, then one more every 6 minutes. Try again in {duration}.",
            duration = &duration
        ),
        None => tr!("This channel can publish 10 messages in a row, then one more every 6 minutes. Try again in a few minutes."),
    };
    show_rate_limited(tr!("This channel is at its publishing limit"), retry_after, Some(describe), None);
}

pub fn show_message_send_failed(MessageSendFailed { has_attachments, reason }: MessageSendFailed) {
    let message = reason.unwrap_or_else(|| {
        if has_attachments {
            tr!("One or more attachments couldn't be read or uploaded. The file may have been moved or deleted. Add it again and retry.")
        } else {
            tr!("Try sending your message again.")
        }
    });
    show_generic_error_modal(Some(tr!("Your message didn't send")), message);
}

fn slowmode_wait(seconds: u32) -> Str {
    let (minutes, rest) = (seconds / 60, seconds % 60);
    match (minutes, rest) {
        (0, seconds) => {
            tr!("Slowmode is on. Wait {seconds, plural, one {# second} other {# seconds}} before sending another.", seconds = seconds)
        }
        (minutes, 0) => {
            tr!("Slowmode is on. Wait {minutes, plural, one {# minute} other {# minutes}} before sending another.", minutes = minutes)
        }
        (minutes, seconds) => tr!(
            "Slowmode is on. Wait {minutes, plural, one {# minute} other {# minutes}} and {seconds, plural, one {# second} other {# seconds}} before sending another.",
            minutes = minutes,
            seconds = seconds
        ),
    }
}

pub fn show_slowmode_rate_limited(seconds: f64) {
    show_generic_error_modal(Some(tr!("Slowmode active")), slowmode_wait(seconds.max(0.0) as u32));
}

pub fn show_mature_content_rejected(channel_id: Option<Id>) {
    let kind = rx::untracked(|| channels().get_channel(channel_id?).map(|channel| channel.kind));
    let message = match kind {
        Some(channel_types::GROUP_DM) => tr!(
            "This group is not marked for mature content. The group owner can turn on Mature content in the group settings if everyone in the group is 18 or older."
        ),
        Some(channel_types::DM) => tr!(
            "You or the person you are messaging has chosen to block sensitive media in direct messages. Each of you can change this in {sensitiveContentSettingsPath}.",
            sensitiveContentSettingsPath = format_user_settings_path("privacy_safety", Some("sensitive-content"))
        ),
        _ => tr!(
            "This channel is not marked for mature content. Mature content can only be sent in channels marked for mature content. Ask a moderator to update this channel if appropriate."
        ),
    };
    show_generic_error_modal(Some(tr!("Mature content not allowed")), message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_is_said_in_minutes_and_seconds() {
        assert_eq!(&*slowmode_wait(1), "Slowmode is on. Wait 1 second before sending another.");
        assert_eq!(&*slowmode_wait(120), "Slowmode is on. Wait 2 minutes before sending another.");
        assert_eq!(&*slowmode_wait(61), "Slowmode is on. Wait 1 minute and 1 second before sending another.");
    }
}
