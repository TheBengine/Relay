// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/transport/{PooledGatewayConnection,GatewaySessionPool}.ts and
// features/platform/state/auth_session/AuthSessionLifecycle.ts: what they do to the stores

use crate::app::resettable_states;
use crate::live::news::{tell, News};
use crate::member::guild_members::later;
use crate::presence::local_presence_intent::{restore_local_presence_intent, AccountPresenceIntent};
use crate::user::custom_status::CustomStatus;
use crate::*;
use base::wire::When;
use base::{Id, Str};
use host::account_work::Transition;
use host::gateway::{self, connection, Live, PresenceUpdate, Problem, Surroundings};
use host::log::Logger;
use host::session::{session, State};
use serde_json::{json, Value};

const LOGGER: Logger = Logger::new("PooledGatewayConnection");

/// The community that is open, or the one of the open channel.
fn select_foreground_activation_guild_id() -> Option<Id> {
    selected_guild().selected_guild_id().filter(|id| *id != Id::FAVORITES).or_else(|| {
        let channel = navigation().channel_id().and_then(|id| channels().get_channel(id));
        channel.and_then(|channel| channel.guild_id)
    })
}

fn iso(at: f64) -> Str {
    When::from_ms(at).iso().into()
}

fn gateway_presence() -> Option<gateway::Presence> {
    let store = local_presence();
    store.get_gateway_presence()?;
    let custom_status = store.custom_status().map(|status| gateway::CustomStatus {
        text: status.text,
        expires_at: status.expires_at.map(iso),
        emoji_id: status.emoji_id,
        emoji_name: status.emoji_name,
        emoji_animated: status.emoji_animated,
    });
    Some(gateway::Presence { status: store.status(), afk: store.afk(), mobile: false, custom_status })
}

/// The connection asks once at each start, which is when the source tells these stores of the new session.
fn presence_of_new_connection() -> Option<gateway::Presence> {
    rx::untracked(|| {
        local_presence().handle_session_changing(false);
        initialization().set_connecting();
        gateway_presence()
    })
}

fn sync_foreground_presence() {
    if let Some(presence) = rx::untracked(gateway_presence) {
        connection().update_presence(PresenceUpdate {
            status: presence.status,
            afk: Some(presence.afk),
            mobile: Some(presence.mobile),
            custom_status: Some(presence.custom_status),
        });
    }
}

fn complete_live_session() {
    thread_subscriptions().handle_connection_ready();
    local_presence().update_presence();
    tell(News::TypingReset);
    tell(News::PlacesChanged);
    // After what READY brings.
    if cfg!(target_arch = "wasm32") {
        later::soon(|| guild_members().handle_connection_resumed());
    }
}

/// The fields are the source's, so that both windows find each other's.
fn presence_intent_to_json(intent: &AccountPresenceIntent) -> Value {
    let custom_status = intent.custom_status.as_ref().map(|status| {
        json!({
            "text": status.text,
            "expiresAt": status.expires_at.map(iso),
            "emojiId": status.emoji_id,
            "emojiName": status.emoji_name,
            "emojiAnimated": status.emoji_animated,
        })
    });
    json!({
        "status": intent.status,
        "statusResetsAt": intent.status_resets_at.map(iso),
        "statusResetsTo": intent.status_resets_to,
        "customStatus": custom_status,
        "capturedAt": intent.captured_at,
    })
}

fn presence_intent_from_json(intent: &Value) -> Option<AccountPresenceIntent> {
    let text = |value: &Value| value.as_str().map(|text| Str::from(text.to_string()));
    let moment = |value: &Value| value.as_str().and_then(When::parse).map(When::ms);
    let custom_status = &intent["customStatus"];
    Some(AccountPresenceIntent {
        status: text(&intent["status"])?,
        status_resets_at: moment(&intent["statusResetsAt"]),
        status_resets_to: text(&intent["statusResetsTo"]),
        custom_status: custom_status.is_object().then(|| CustomStatus {
            text: text(&custom_status["text"]),
            expires_at: moment(&custom_status["expiresAt"]),
            emoji_id: custom_status["emojiId"].as_str().and_then(Id::parse),
            emoji_name: text(&custom_status["emojiName"]),
            emoji_animated: custom_status["emojiAnimated"].as_bool(),
        }),
        captured_at: intent["capturedAt"].as_f64()?,
    })
}

/// How the user was seen when this account was left, until its settings are there.
pub fn restore_presence_of_account() {
    let intent = session().current_account().and_then(|account| presence_intent_from_json(account.presence_intent.as_ref()?));
    restore_local_presence_intent(intent.as_ref());
}

/// The connection of the account has ended.
fn retire_foreground() {
    local_presence().handle_session_changing(true);
    resettable_states::reset_all();
}

pub(super) fn start() {
    connection().install(Surroundings {
        selected_guild: || rx::untracked(select_foreground_activation_guild_id),
        presence: presence_of_new_connection,
        is_mobile: || false,
        shows_restored_view: || rx::untracked(|| initialization().is_stale()),
    });
    connection().on_live(|live| rx::batch(|| rx::untracked(|| on_live(live)))).forever();
    connection().on_problem(|problem| rx::batch(|| rx::untracked(|| on_problem(problem)))).forever();

    session().install_presence(|| local_presence().capture_intent().map(|intent| presence_intent_to_json(&intent)));
    // Of the account that is left, while its values can still be written.
    host::storage::app()
        .before_scope_change(|_| {
            if rx::untracked(|| session().state()) != State::Initializing {
                user_settings().handle_account_transition();
            }
        })
        .forever();
    session()
        .on_reset(|transition| {
            rx::batch(|| {
                rx::untracked(|| {
                    retire_foreground();
                    match transition {
                        Transition::Logout => initialization().reset(),
                        Transition::AccountSwitch => {
                            initialization().set_loading();
                            restore_presence_of_account();
                        }
                    }
                })
            })
        })
        .forever();

    let selected = || (select_foreground_activation_guild_id(), selected_guild().selection_nonce());
    rx::reaction(selected, |(guild_id, _), _| {
        if let Some(guild_id) = guild_id {
            connection().sync_guild(guild_id, false);
        }
    })
    .forever();
    // One reaction for both, as READY brings the settings and the presence would go out twice.
    rx::reaction(
        || (connection().ready.get(), local_presence().presence_key()),
        |(ready, key), before| {
            if ready || before.1 != key {
                sync_foreground_presence();
            }
        },
    )
    .forever();
    super::ready::start();
}

fn on_live(live: Live) {
    complete_live_session();
    // After RESUMED no READY comes that would say so.
    if live == Live::Resumed {
        initialization().set_ready();
    }
}

fn on_problem(problem: &Problem) {
    match problem {
        Problem::Reported { code, message } => {
            LOGGER.warn(format!("Gateway error: [{code}] {message}"));
            tell(News::GatewayError { code: code.clone(), message: message.clone() });
        }
        Problem::Fatal(error) => {
            LOGGER.error("Fatal gateway parsing failure, forcing crash cleanup");
            retire_foreground();
            initialization().reset();
            tell(News::FatalCrash);
            runtime_crash().trigger_fatal_crash(error.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_presence_is_the_same_after_storage() {
        let intent = AccountPresenceIntent {
            status: "dnd".into(),
            status_resets_at: Some(1_700_000_000_000.0),
            status_resets_to: Some("online".into()),
            custom_status: Some(CustomStatus { text: Some("away".into()), emoji_id: Some(Id(7)), ..Default::default() }),
            captured_at: 5.0,
        };
        let stored = presence_intent_to_json(&intent);
        assert_eq!(stored["statusResetsAt"], "2023-11-14T22:13:20.000Z");
        assert_eq!(presence_intent_from_json(&stored), Some(intent));
        assert_eq!(presence_intent_from_json(&Value::Null), None);
    }
}
