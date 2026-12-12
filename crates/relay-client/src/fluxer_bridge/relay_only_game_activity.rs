//! Opt-in game activity scanner and controls (gap G8, row R60) for the new
//! window, shown inside the "This PC" panel under Privacy & safety.
//!
//! Nothing runs unless the person turned the switch on. Only the chosen game is
//! shared, only with accepted friends on the configured Friends service, and
//! only while it runs.

use super::super::{media, Core};
use crate::game_activity::{self as activity, Action, Settings};
use crate::network::{Command, CommandOrigin, Update};
use crate::relay_web::panel::{self, Block, Field, Section, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use relay_protocol::game_activity as model;
use relay_protocol::Bootstrap;
use serde_json::Value;
use std::cell::RefCell;
use std::time::{Duration, Instant};

struct Pending {
    origin: CommandOrigin,
    request_id: u64,
    action: Action,
}

#[derive(Default)]
struct GameState {
    core: activity::State,
    error: Option<String>,
    account: Option<(String, String)>,
    service: Option<CommandOrigin>,
    visible: bool,
    pending: Option<Pending>,
    might_be_shared: bool,
    retry_after: Option<Instant>,
    shown: String,
}

impl GameState {
    fn decide(&self, settings: &Settings, connected: bool, now: Instant) -> Action {
        let action = self.core.decide(settings, connected, true, now);
        if connected
            && action == Action::Nothing
            && self.might_be_shared
            && (!settings.enabled || self.core.selected.is_none())
        {
            Action::Withdraw
        } else {
            action
        }
    }

    fn complete(&mut self, result: Result<Option<model::GameActivity>, String>, now: Instant) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        match result {
            Ok(_) => {
                self.core.sent(&pending.action, now);
                self.might_be_shared = pending.action != Action::Withdraw;
                self.retry_after = None;
                self.error = None;
            }
            Err(error) => {
                self.error = Some(error);
                self.retry_after = Some(now + Duration::from_secs(5));
            }
        }
    }

    fn signature(&self, settings: &Settings, now: Instant) -> String {
        format!(
            "{}|{}|{:?}|{:?}|{:?}|{:?}|{}|{}",
            settings.enabled,
            settings.share_join,
            self.core.running,
            self.core.selected,
            self.core.shared_game(now),
            self.error,
            self.visible,
            self.service.is_some(),
        )
    }
}

thread_local! {
    static STATE: RefCell<GameState> = RefCell::new(GameState::default());
}

pub(super) fn settings() -> Settings {
    media::prefs_get::<Settings>("game_activity").unwrap_or_default()
}

fn save_settings(settings: &Settings) -> Result<(), ApiError> {
    media::prefs_set("game_activity", settings)
        .map_err(|error| ApiError::new(ErrorCode::Failed, format!("Could not save: {error}")))
}

fn people_url() -> Option<String> {
    super::account::with_controller(|controller| {
        controller
            .provider
            .as_ref()
            .and_then(|provider| provider.people_url().ok())
    })
}

fn find_service(core: &Core) -> Option<(CommandOrigin, bool)> {
    let url = people_url()?;
    let account = super::account::relay_account()?;
    let bootstrap: &Bootstrap = core
        .servers()
        .iter()
        .find(|b| core.server_url(&b.server_id) == Some(url.as_str()))?;
    let linked = bootstrap.linked_identities.iter().any(|l| {
        l.user_id == bootstrap.user.id
            && l.issuer == account.issuer
            && l.handle == account.handle
    });
    if !linked
        || !bootstrap.capabilities.iter().any(|c| c == "people-v1")
        || !bootstrap.capabilities.iter().any(|c| c == model::CAPABILITY)
    {
        return None;
    }
    let visible = bootstrap.presence.iter().any(|p| {
        p.user_id == bootstrap.user.id
            && matches!(p.status.as_str(), "online" | "away" | "dnd")
    });
    Some((
        CommandOrigin {
            url,
            server_id: bootstrap.server_id.clone(),
            user_id: bootstrap.user.id.clone(),
        },
        visible,
    ))
}

/// Polls the background process sampler and sends `SetGameActivity` when due.
pub(super) fn tick(core: &mut Core) {
    let now = Instant::now();
    let saved = settings();
    let current_account = super::account::relay_account().map(|a| (a.issuer, a.handle));
    let found = find_service(core);
    let mut command_to_send: Option<(CommandOrigin, Option<model::Share>, Action)> = None;
    let mut redraw = false;

    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.account != current_account {
            *state = GameState {
                account: current_account,
                ..Default::default()
            };
        }
        match &found {
            Some((origin, visible)) => {
                if state.service.as_ref().is_some_and(|old| old != origin) {
                    let account = state.account.clone();
                    *state = GameState {
                        account,
                        ..Default::default()
                    };
                }
                state.service = Some(origin.clone());
                state.visible = *visible;
            }
            None => {
                state.service = None;
                state.visible = false;
            }
        }
        let mut effective = saved.clone();
        effective.enabled &= state.visible && state.service.is_some();
        if effective.enabled {
            state.core.collect();
            if state.core.should_sample(&effective, now) {
                state.core.start_sample(activity::running_names, now);
            }
        } else {
            state.core.stop_sampling();
        }
        if state.service.is_none() {
            state.core.disconnected();
            state.pending = None;
        }
        if state.pending.is_none() && state.retry_after.is_none_or(|at| now >= at) {
            let action = state.decide(&effective, state.service.is_some(), now);
            if action != Action::Nothing {
                if let Some(origin) = state.service.clone() {
                    let share = match &action {
                        Action::Publish { game_id, join } => Some(model::Share {
                            game_id: game_id.clone(),
                            join: join.clone(),
                        }),
                        _ => None,
                    };
                    command_to_send = Some((origin, share, action));
                }
            }
        }
        if !saved.enabled
            && !state.core.is_sharing()
            && !state.might_be_shared
            && state.pending.is_none()
        {
            state.core.clear();
        }
        let sig = state.signature(&saved, now);
        if state.shown != sig {
            state.shown = sig;
            redraw = true;
        }
    });

    if let Some((origin, share, action)) = command_to_send {
        let request_id = core.request_id();
        let sent = core.send(Command::SetGameActivity {
            origin: origin.clone(),
            share,
            request_id,
        });
        STATE.with(|cell| {
            let mut state = cell.borrow_mut();
            match sent {
                Ok(()) => {
                    state.might_be_shared |= matches!(action, Action::Publish { .. });
                    state.pending = Some(Pending {
                        origin,
                        request_id,
                        action,
                    });
                }
                Err(refused) => {
                    let msg = refused
                        .body
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("Relay is busy. Try again.")
                        .to_owned();
                    state.error = Some(msg);
                    state.retry_after = Some(now + Duration::from_secs(5));
                }
            }
        });
    }

    if redraw {
        let view = super::panels::this_pc_view();
        crate::fluxer_bridge::relay_only::i18n::deliver(
            core,
            &Outgoing::event("panel", super::panels::event("this_pc", None, &view)).to_json(),
        );
    }
}

pub(super) fn on_update(core: &mut Core, update: &Update) {
    let Update::GameActivityResult {
        origin,
        request_id,
        result,
    } = update
    else {
        return;
    };
    let handled = STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state
            .pending
            .as_ref()
            .is_none_or(|p| &p.origin != origin || p.request_id != *request_id)
        {
            return false;
        }
        state.complete(result.clone(), Instant::now());
        true
    });
    if handled {
        let view = super::panels::this_pc_view();
        crate::fluxer_bridge::relay_only::i18n::deliver(
            core,
            &Outgoing::event("panel", super::panels::event("this_pc", None, &view)).to_json(),
        );
    }
}

/// Extra section appended to the "This PC" panel showing detected games,
/// sharing status, and optional Steam lobby invite link.
pub(super) fn section() -> Option<Section> {
    let saved = settings();
    let now = Instant::now();
    STATE.with(|cell| {
        let state = cell.borrow();
        if !saved.enabled {
            if !state.might_be_shared && state.pending.is_none() && state.error.is_none() {
                return None;
            }
            let mut sec = Section::new("relay-game-activity", "Game activity", None);
            if state.might_be_shared || state.pending.is_some() {
                sec.blocks.push(Block::Status {
                    text: "Nothing is checked. Stopping the shared status; waiting for Friends to confirm.".into(),
                    busy: true,
                });
            }
            if let Some(error) = &state.error {
                sec.blocks.push(Block::Error {
                    text: format!("Stopping was not confirmed: {error}. Relay will retry."),
                });
            }
            return Some(sec);
        }

        let mut sec = Section::new(
            "relay-game-activity",
            "Game activity",
            Some("Choose which running game your friends can see on the Friends service."),
        );
        let connected = state.service.is_some();
        if !connected {
            sec.blocks.push(Block::Note {
                text: "Sign in to Friends to share (an older service may not support this). Once connected, you can keep any community selected.".into(),
            });
        } else if !state.visible {
            sec.blocks.push(Block::Note {
                text: "Paused while you are invisible or offline on Friends.".into(),
            });
        }

        if state.core.running.is_empty() {
            sec.blocks.push(Block::Note {
                text: "No supported game is running.".into(),
            });
        } else {
            let mut options = vec![panel::Choice {
                value: String::new(),
                label: "Don't share a game".into(),
                description: None,
                disabled: false,
            }];
            for id in &state.core.running {
                if let Some(game) = model::find(id) {
                    options.push(panel::Choice {
                        value: (*id).to_owned(),
                        label: game.name.to_owned(),
                        description: None,
                        disabled: false,
                    });
                }
            }
            sec.fields.push(Field::Choice {
                id: "game_activity_selected".into(),
                label: "Games Relay recognizes right now".into(),
                value: state.core.selected.clone().unwrap_or_default(),
                options,
                error: None,
            });
        }

        if let Some(game) = state
            .core
            .shared_game(now)
            .filter(|_| state.visible)
            .and_then(model::find)
        {
            sec.blocks.push(Block::Success {
                text: format!("Friends can see: {}", game.name),
            });
        }

        sec.fields.push(Field::check(
            "game_activity_join",
            "Show a Join button",
            "Relay cannot find your lobby by itself. Friends get a Join button only for a Steam lobby link you paste below, for the same game, and they must confirm before anything opens.",
            saved.share_join,
        ));

        if saved.share_join {
            let text = state.core.join_text.trim();
            let valid = !text.is_empty()
                && state
                    .core
                    .selected
                    .as_deref()
                    .and_then(model::find)
                    .is_some_and(|game| model::join_link(game, text).is_some());
            sec.fields.push(Field::Text {
                id: "game_activity_link".into(),
                label: "Steam lobby link".into(),
                value: state.core.join_text.clone(),
                placeholder: Some("steam://joinlobby/<game>/<lobby>/<user>".into()),
                max: Some(100),
                error: (!text.is_empty() && !valid).then(|| {
                    "Not shared: use a Steam lobby link (steam://joinlobby/…) for the game you chose.".into()
                }),
            });
            if valid {
                sec.blocks.push(Block::Success {
                    text: "This link will be shown to your friends while the game runs.".into(),
                });
            }
        }

        if let Some(error) = &state.error {
            sec.blocks.push(Block::Error { text: error.clone() });
        }

        if state.might_be_shared {
            sec.actions.push(panel::Action::new(
                "stop_game_activity",
                "Stop sharing now",
                Variant::Secondary,
            ));
        }
        Some(sec)
    })
}

pub(super) fn handles_field(field: &str) -> bool {
    matches!(
        field,
        "game_activity" | "game_activity_selected" | "game_activity_join" | "game_activity_link"
    )
}

pub(super) fn input(field: &str, value: &Value) -> Result<(), ApiError> {
    let mut saved = settings();
    match field {
        "game_activity" => {
            let on = value
                .as_bool()
                .ok_or_else(|| ApiError::field(field, "Expected on or off."))?;
            saved.enabled = on;
            save_settings(&saved)?;
            STATE.with(|cell| cell.borrow_mut().error = None);
        }
        "game_activity_join" => {
            let on = value
                .as_bool()
                .ok_or_else(|| ApiError::field(field, "Expected on or off."))?;
            saved.share_join = on;
            save_settings(&saved)?;
            STATE.with(|cell| cell.borrow_mut().error = None);
        }
        "game_activity_selected" => {
            let id = value
                .as_str()
                .ok_or_else(|| ApiError::field(field, "Expected text."))?;
            STATE.with(|cell| {
                let mut state = cell.borrow_mut();
                state.core.selected = (!id.is_empty()).then(|| id.to_owned());
            });
        }
        "game_activity_link" => {
            let link = value
                .as_str()
                .ok_or_else(|| ApiError::field(field, "Expected text."))?;
            STATE.with(|cell| {
                cell.borrow_mut().core.join_text = link.chars().take(100).collect();
            });
        }
        _ => return Err(ApiError::field("field", "Unknown game activity setting.")),
    }
    Ok(())
}

pub(super) fn action(action: &str) -> Result<(), ApiError> {
    if action != "stop_game_activity" {
        return Err(ApiError::field("action", "Unknown button."));
    }
    let mut saved = settings();
    saved.enabled = false;
    save_settings(&saved)?;
    STATE.with(|cell| cell.borrow_mut().error = None);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_stop_retains_confirmed_activity_and_retries_after_sending_is_disabled() {
        let now = Instant::now();
        let mut ui = GameState::default();
        let on = Settings {
            enabled: true,
            share_join: false,
        };
        ui.core.accept(vec!["terraria"]);
        let publish = ui.core.decide(&on, true, true, now);
        ui.core.sent(&publish, now);
        ui.might_be_shared = true;
        let off = Settings::default();
        ui.core.stop_sampling();
        let action = ui.core.decide(&off, true, true, now);
        assert_eq!(action, Action::Withdraw);
        let origin = CommandOrigin {
            url: "https://accounts.invalid/people".into(),
            server_id: "friends".into(),
            user_id: "me".into(),
        };
        ui.pending = Some(Pending {
            origin: origin.clone(),
            request_id: 1,
            action: action.clone(),
        });
        ui.complete(Err("offline".into()), now);
        assert!(ui.core.is_sharing());
        assert_eq!(ui.retry_after, Some(now + Duration::from_secs(5)));
        ui.pending = Some(Pending {
            origin,
            request_id: 2,
            action,
        });
        ui.complete(Ok(None), now + Duration::from_secs(5));
        assert!(!ui.core.is_sharing());
        assert!(!ui.might_be_shared);
        assert_eq!(ui.core.decide(&off, true, true, now), Action::Nothing);
    }

    #[test]
    fn lost_first_publication_acknowledgement_still_requires_a_stop() {
        let now = Instant::now();
        let mut ui = GameState::default();
        let origin = CommandOrigin {
            url: "https://accounts.invalid/people".into(),
            server_id: "friends".into(),
            user_id: "me".into(),
        };
        ui.might_be_shared = true;
        ui.pending = Some(Pending {
            origin,
            request_id: 9,
            action: Action::Publish {
                game_id: "terraria".into(),
                join: None,
            },
        });
        ui.complete(Err("reply lost".into()), now);
        assert!(!ui.core.is_sharing());
        assert!(ui.might_be_shared);
        assert_eq!(ui.decide(&Settings::default(), true, now), Action::Withdraw);
        assert_eq!(ui.decide(&Settings::default(), false, now), Action::Nothing);
    }
}
