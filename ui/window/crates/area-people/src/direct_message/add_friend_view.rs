// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/direct_message/AddFriendView.tsx, AddFriendForm.tsx and
// features/relationship/utils/RelationshipActionUtils.tsx, getSendFriendRequestErrorMessage

use base::constants::account_tier_constants::tier_gated_actions;
use base::constants::api_error_codes::api_error_codes as codes;
use base::tr;
use css::{AddFriendForm as form_styles, AddFriendView as styles};
use icons::UserCirclePlusIcon;
use state::relationship::relationship_commands;
use state::user::account_gates::can_perform;
use state::{runtime_config, slots, users};
use ui::components::form::Input;
use ui::{Button, Trans};
use view::prelude::*;

/// Why a friend request was refused; the server's own words go first.
pub fn get_send_friend_request_error_message(code: Option<&str>, message: Option<Str>) -> Str {
    if let Some(message) = message.filter(|message| !message.is_empty()) {
        return message;
    }
    match code {
        Some(codes::FRIEND_REQUEST_BLOCKED) => tr!("They're not accepting friend requests right now."),
        Some(codes::CANNOT_SEND_FRIEND_REQUEST_TO_BLOCKED_USER) => tr!("Unblock them first to send a friend request."),
        Some(codes::CANNOT_SEND_FRIEND_REQUEST_TO_SELF) => tr!("You can't send a friend request to yourself."),
        Some(codes::ALREADY_FRIENDS) => tr!("You're already friends with this user."),
        Some(codes::UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS) => tr!("Finish signing up to send friend requests."),
        Some(codes::FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED) => tr!("Confirm your email before sending friend requests."),
        Some(codes::FRIENDS_DISABLED) => tr!("Friend requests are turned off on this instance."),
        _ => tr!("Couldn't send the friend request. Try again."),
    }
}

/// The name and its four digits; `None` when that cannot be anybody.
fn parse_input(input: &str, username_only: bool) -> Option<(String, String)> {
    let (name, digits) = input.trim().split_once('#').unwrap_or((input.trim(), "0000"));
    let is_zeros = !digits.is_empty() && digits.len() <= 4 && digits.bytes().all(|digit| digit == b'0');
    let digits = if username_only && is_zeros { "0000" } else { digits };
    let is_valid = !name.is_empty() && digits.len() == 4 && digits.bytes().all(|digit| digit.is_ascii_digit());
    is_valid.then(|| (name.to_owned(), digits.to_owned()))
}

#[derive(Clone, PartialEq)]
enum Outcome {
    Sent,
    Failed(Str),
}

#[component]
pub fn AddFriendForm() -> Node {
    let input = use_state(Str::default);
    let is_loading = use_state(|| false);
    let outcome = use_state(|| None::<Outcome>);
    let config = runtime_config();
    let username_only = config.uses_unique_usernames();
    let example: Str = if username_only { config.product_name() } else { format!("{}#0000", config.product_name()).into() };
    let gate = can_perform(users().get_current_user().as_deref(), tier_gated_actions::FRIEND_REQUEST, false);
    if !gate.allowed {
        return if slots::ACCOUNT_GATE.is_filled() { slots::ACCOUNT_GATE.call(gate) } else { Node::Empty };
    }
    let explain = with!((example) move |code: Option<&str>, message: Option<Str>| match code {
        Some(codes::NO_USERS_WITH_FLUXERTAG_EXIST) => tr!("No user found with that username."),
        Some(codes::DISCRIMINATOR_REQUIRED) if username_only => tr!("Enter a valid username."),
        Some(codes::DISCRIMINATOR_REQUIRED) => {
            tr!("Enter a valid username ({exampleRelayTagFull}).", exampleRelayTagFull = example.clone())
        }
        _ => get_send_friend_request_error_message(code, message),
    });
    let submit = move |event: AnyEvent| {
        event.prevent_default();
        let Some((name, digits)) = parse_input(&input.get(), username_only) else {
            outcome.set(Some(Outcome::Failed(explain(Some(codes::NO_USERS_WITH_FLUXERTAG_EXIST), None))));
            return;
        };
        is_loading.set(true);
        let explain = explain.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let result = relationship_commands::send_friend_request_by_tag(&name, &digits).await;
            is_loading.set(false);
            match result {
                Ok(()) => {
                    outcome.set(Some(Outcome::Sent));
                    input.set(Str::default());
                }
                Err(error) => {
                    let text = explain(error.code.as_deref(), error.message.clone());
                    outcome.set(Some(Outcome::Failed(text)));
                }
            }
        });
    };
    let button = jsx! {
        <Button type="submit" disabled={is_loading.get() || input.get().trim().is_empty()} submitting={is_loading.get()}
            className={form_styles::inlineButton} compact={true} data-flx="channel.direct-message.add-friend-form.button.submit">
            {tr!("Send request")}
        </Button>
    };
    let has_failed = matches!(outcome.get(), Some(Outcome::Failed(_)));
    let answer = outcome.get().map(|outcome| match outcome {
        Outcome::Failed(text) => jsx! {
            <p className={form_styles::errorMessage} data-flx="channel.direct-message.add-friend-form.error-message">{text}</p>
        },
        Outcome::Sent => jsx! {
            <p className={form_styles::successMessage} data-flx="channel.direct-message.add-friend-form.success-message">{tr!("Friend request sent")}</p>
        },
    });
    jsx! {
        <form onSubmit={submit} className={form_styles::form} data-flx="channel.direct-message.add-friend-form.form.submit">
            <div className={cx![form_styles::container, form_styles::containerDesktop]} data-flx="channel.direct-message.add-friend-form.container">
                <Input
                    type="text"
                    value={input.get()}
                    onChange={move |event: AnyEvent| {
                        input.set(event.value().into());
                        outcome.set(None);
                    }}
                    placeholder={if username_only { tr!("Friend's username") } else { example }}
                    className={cx![form_styles::input, form_styles::inputDesktop, (has_failed, form_styles::inputError)]}
                    disabled={is_loading.get()}
                    aria-label={tr!("Friend's username")}
                    rightElement={button}
                    data-flx="channel.direct-message.add-friend-form.input.text"
                />
            </div>
            {answer}
        </form>
    }
}

#[component]
pub fn AddFriendView() -> Node {
    let gate = can_perform(users().get_current_user().as_deref(), tier_gated_actions::FRIEND_REQUEST, false);
    let inside = if gate.allowed {
        jsx! {
            <>
                <UserCirclePlusIcon weight="fill" className={styles::heroIcon} data-flx="channel.direct-message.add-friend-view.hero-icon" />
                <h2 className={styles::title} data-flx="channel.direct-message.add-friend-view.title">{tr!("Add friend")}</h2>
                <p className={styles::subtitle} data-flx="channel.direct-message.add-friend-view.subtitle">
                    <Trans>{tr!("You can add friends with their username.")}</Trans>
                </p>
                <div className={styles::formContainer} data-flx="channel.direct-message.add-friend-view.form-container">
                    <AddFriendForm />
                </div>
            </>
        }
    } else {
        jsx! { <AddFriendForm /> }
    };
    jsx! {
        <div className={styles::friendRequestContainer} data-flx="channel.direct-message.add-friend-view.add-friend-container">
            <div className={styles::card} data-flx="channel.direct-message.add-friend-view.card">{inside}</div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names() {
        let read = |text, only| parse_input(text, only).map(|(name, digits)| format!("{name}/{digits}"));
        assert_eq!(read(" Mira ", true).as_deref(), Some("Mira/0000"));
        assert_eq!(read("Mira#0", true).as_deref(), Some("Mira/0000"));
        assert_eq!(read("Mira#0", false), None);
        assert_eq!(read("Mira#1234", false).as_deref(), Some("Mira/1234"));
        assert_eq!(read("#1234", false), None);
        assert_eq!(read("Mira#12#4", false), None);
    }
}
