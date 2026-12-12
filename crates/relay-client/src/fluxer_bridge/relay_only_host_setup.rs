//! "Create a server on this PC" (`flow.open {kind: "host_setup"}`, row R41),
//! the relay-web form of the egui creation choices (`server_creation.rs`)
//! and the steps after "Create server":
//!
//! 1. Choose: server encryption and how friends connect, with the egui
//!    words (`server_creation::protection_*`, `route_*`, the iroh disclosure
//!    and the Tailscale requirements).
//! 2. `Command::CreateLocal` (the same new data folder and start the egui
//!    button uses), then `Update::LocalReady` or `LocalHostFailed`.
//! 3. The first account, in the join dialog's account step on
//!    http://127.0.0.1:4580 (`join::start_local`): registering carries the
//!    chosen protection as `initial_protection`, as egui does.
//! 4. The chosen way of connecting: it is saved as egui's `pending_creation`
//!    plan for exactly this server, so the classic window resumes it too.
//!    "Without extra accounts" starts at once (`Command::HostIroh`), then
//!    the plan is done; Tailscale needs its own sign-in, which is in the
//!    classic window for now, so that plan stays saved for it.
//! 5. Ready: "Invite friends" turns the dialog into the invite dialog.
//!
//! Not in this window yet: choosing an older server kept on this PC
//! (egui's list above the choices) and making the first account from the
//! Relay account; both are said in the dialog.

use super::super::super::{media, Core};
use super::join;
use crate::app::host_setup_ui::Choice;
use crate::app::server_creation as words;
use crate::network::{Command, Update};
use crate::relay_web::panel::{self, Action, Block, Field, FlowView, Variant};
use relay_fluxer_bridge::relay_host::ApiError;
use relay_protocol::ProtectionLevel;
use serde_json::Value;

pub(super) enum Step {
    Choose,
    /// `CreateLocal` went out; waiting for the server to answer.
    Starting,
    /// The first account (or signing in, when the server already has one).
    Account(Box<join::Join>),
    /// `HostIroh` went out for this server.
    Sharing { server_id: String },
    /// The way of connecting did not start; the plan stays saved.
    ShareFailed { server_id: String, error: String },
    /// Done. `server_id` is the new server; `tailscale` says its sharing is
    /// still to be set up in the classic window.
    Ready { server_id: String, tailscale: bool },
}

pub(super) struct HostSetup {
    protection: ProtectionLevel,
    route: Choice,
    pub(super) step: Step,
    error: Option<String>,
}

fn route_value(route: Choice) -> &'static str {
    match route {
        Choice::Iroh => "iroh",
        Choice::Tailscale => "tailscale",
    }
}

fn protection_value(level: ProtectionLevel) -> &'static str {
    match level {
        ProtectionLevel::Protected => "protected",
        ProtectionLevel::Open => "open",
    }
}

pub(super) fn start() -> HostSetup {
    // egui's recommendation: encryption on, connecting without extra accounts.
    // When iroh is missing the choice is shown as unavailable, never swapped.
    HostSetup { protection: ProtectionLevel::Protected, route: Choice::Iroh, step: Step::Choose, error: None }
}

pub(super) fn input(host: &mut HostSetup, field: &str, value: &Value) -> Result<(), ApiError> {
    if let Step::Account(join) = &mut host.step {
        return join::input(join, field, value);
    }
    if !matches!(host.step, Step::Choose) {
        return Err(ApiError::field("field", "This step has nothing to fill in."));
    }
    let text = value.as_str().ok_or_else(|| ApiError::field(field, "Expected text."))?;
    match field {
        "protection" => {
            host.protection = match text {
                "protected" => ProtectionLevel::Protected,
                "open" => ProtectionLevel::Open,
                _ => return Err(ApiError::field(field, "Unknown choice.")),
            }
        }
        "route" => {
            host.route = match text {
                "iroh" => Choice::Iroh,
                "tailscale" => Choice::Tailscale,
                _ => return Err(ApiError::field(field, "Unknown choice.")),
            }
        }
        _ => return Err(ApiError::field("field", "This step has no such field.")),
    }
    host.error = None;
    Ok(())
}

fn send(core: &Core, command: Command) -> Result<(), String> {
    core.send(command).map_err(|refused| {
        refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.").to_owned()
    })
}

/// Before a new local server starts, the older ones in the community list
/// are remembered so they can be opened again (egui `remember_current_local`).
fn remember_current_local() -> Result<(), String> {
    let saved: Vec<crate::community::SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    for community in &saved {
        if community.url == join::LOCAL_URL && crate::local_host::community_directory(&community.server_id).is_ok() {
            crate::local_host::remember_community(community)?;
        }
    }
    Ok(())
}

fn create(core: &mut Core, host: &mut HostSetup) {
    host.error = None;
    if host.route == Choice::Iroh && !crate::iroh_route::available() {
        host.error = Some(words::IROH_UNAVAILABLE.into());
        return;
    }
    let Some(server) = crate::local_host::server_binary() else {
        host.error = Some("The bundled server is missing. Reinstall Relay to restore it.".into());
        return;
    };
    if let Err(error) = remember_current_local() {
        host.error = Some(error);
        return;
    }
    let request = uuid::Uuid::new_v4().to_string();
    match send(core, Command::CreateLocal { server, request }) {
        Ok(()) => host.step = Step::Starting,
        Err(error) => host.error = Some(error),
    }
}

fn start_iroh(core: &mut Core, host: &mut HostSetup, server_id: String) {
    let command = crate::local_host::server_binary()
        .ok_or_else(|| "Extract the complete Relay package before hosting.".to_owned())
        .and_then(|server| Ok(Command::HostIroh { server, data: crate::local_host::data_directory()? }));
    match command.and_then(|command| send(core, command)) {
        Ok(()) => host.step = Step::Sharing { server_id },
        Err(error) => host.step = Step::ShareFailed { server_id, error },
    }
}

/// egui `remember_creation_route`: the plan, bound to this exact server.
fn save_plan(server_id: &str, route: Choice) {
    if let Some(plan) = words::Pending::new(server_id, route, words::now_secs()) {
        if let Err(error) = media::prefs_set("pending_creation", &plan) {
            eprintln!("relay-web: the chosen way of connecting was not saved: {error}");
        }
    }
}

/// egui `clear_creation_plan`: only this server's own plan is removed.
fn clear_plan(server_id: &str) {
    let plan: Option<words::Pending> = media::prefs_get("pending_creation");
    if plan.is_some_and(|plan| plan.server_id == server_id) {
        if let Err(error) = media::prefs_set("pending_creation", &Value::Null) {
            eprintln!("relay-web: the finished plan was not cleared: {error}");
        }
    }
}

/// The first account exists and Relay is signed in to the new server.
fn signed_in(core: &mut Core, host: &mut HostSetup, server_id: String) {
    save_plan(&server_id, host.route);
    match host.route {
        Choice::Iroh => start_iroh(core, host, server_id),
        Choice::Tailscale => host.step = Step::Ready { server_id, tailscale: true },
    }
}

/// A button. `Ok(Some(server_id))` asks the caller to open the invite dialog
/// for that server in place of this one; `Ok(None)` with `close` ends it.
pub(super) enum Outcome {
    Stay,
    Close,
    Invite(String),
}

pub(super) fn action(core: &mut Core, host: &mut HostSetup, action: &str) -> Result<Outcome, ApiError> {
    if let Step::Account(join) = &mut host.step {
        if action == "cancel_own" {
            return Ok(Outcome::Close);
        }
        // The account step closes only by signing in, which `on_update` sees.
        join::action(core, join, action)?;
        return Ok(Outcome::Stay);
    }
    match (action, &host.step) {
        ("create", Step::Choose) => create(core, host),
        ("cancel", Step::Choose) | ("done", Step::Ready { .. }) => return Ok(Outcome::Close),
        ("retry", Step::ShareFailed { server_id, .. }) => {
            let server_id = server_id.clone();
            start_iroh(core, host, server_id);
        }
        // egui "Decide later": the server stays as it is, the plan is dropped.
        ("later", Step::ShareFailed { server_id, .. }) => {
            let server_id = server_id.clone();
            clear_plan(&server_id);
            host.step = Step::Ready { server_id, tailscale: false };
        }
        ("invite", Step::Ready { server_id, .. }) => return Ok(Outcome::Invite(server_id.clone())),
        _ => return Err(ApiError::field("action", "This button is not part of this step.")),
    }
    Ok(Outcome::Stay)
}

/// Answers from Relay's core. Returns (changed, close).
pub(super) fn on_update(core: &mut Core, host: &mut HostSetup, update: &Update) -> (bool, bool) {
    match (&mut host.step, update) {
        (Step::Starting, Update::LocalReady { setup_required, .. }) => {
            let join = join::start_local(core, *setup_required, host.protection);
            host.step = Step::Account(Box::new(join));
            (true, false)
        }
        (Step::Starting, Update::LocalHostFailed(error)) => {
            host.error = Some(error.clone());
            host.step = Step::Choose;
            (true, false)
        }
        (Step::Account(join), _) => {
            let signed_in_to = match update {
                // `join::on_update` ends the step only for its own address.
                Update::Connected { bootstrap, .. } | Update::AccountLoginComplete { bootstrap, .. } => {
                    Some(bootstrap.server_id.clone())
                }
                _ => None,
            };
            let (changed, done) = join::on_update(core, join, update);
            match signed_in_to.filter(|_| done) {
                Some(server_id) => {
                    signed_in(core, host, server_id);
                    (true, false)
                }
                None => (changed, false),
            }
        }
        (Step::Sharing { server_id }, Update::IrohReady { .. }) => {
            let server_id = server_id.clone();
            clear_plan(&server_id);
            host.step = Step::Ready { server_id, tailscale: false };
            (true, false)
        }
        (Step::Sharing { server_id }, Update::LocalHostFailed(error)) => {
            host.step = Step::ShareFailed { server_id: server_id.clone(), error: error.clone() };
            (true, false)
        }
        _ => (false, false),
    }
}

pub(super) fn tick(core: &mut Core, host: &mut HostSetup) -> bool {
    match &mut host.step {
        Step::Account(join) => join::tick(core, join),
        _ => false,
    }
}

fn choice(value: &str, label: &str, description: &str, disabled: bool) -> panel::Choice {
    panel::Choice { value: value.into(), label: label.into(), description: Some(description.into()), disabled }
}

fn choose_view(host: &HostSetup, view: &mut FlowView) {
    let iroh_available = crate::iroh_route::available();
    view.blocks.push(Block::Text {
        text: "Your existing servers are kept. One local server runs at a time on this PC.".into(),
    });
    view.blocks.push(Block::Note { text: words::SCOPE.into() });
    view.fields.push(Field::Choice {
        id: "protection".into(),
        label: "Server encryption".into(),
        value: protection_value(host.protection).into(),
        options: [ProtectionLevel::Protected, ProtectionLevel::Open]
            .into_iter()
            .map(|level| {
                choice(protection_value(level), words::protection_title(level), words::protection_reads(level), false)
            })
            .collect(),
        error: None,
    });
    let route_about = |route: Choice| match route {
        Choice::Iroh => words::route_about(route).to_owned(),
        Choice::Tailscale => format!(
            "{} {} Setting up Tailscale is in the classic Relay window for now; it continues there after the server is made.",
            words::route_about(route),
            words::TAILSCALE_REQUIREMENTS[0],
        ),
    };
    view.fields.push(Field::Choice {
        id: "route".into(),
        label: "How friends connect".into(),
        value: route_value(host.route).into(),
        options: [Choice::Iroh, Choice::Tailscale]
            .into_iter()
            .map(|route| {
                let unusable = route == Choice::Iroh && !iroh_available;
                choice(route_value(route), words::route_title(route), &route_about(route), unusable)
            })
            .collect(),
        error: None,
    });
    match host.route {
        Choice::Iroh if !iroh_available => view.blocks.push(Block::Note { text: words::IROH_UNAVAILABLE.into() }),
        Choice::Iroh => {
            if let Some(note) = words::route_note(host.route) {
                view.blocks.push(Block::Note { text: note.into() });
            }
        }
        Choice::Tailscale => {
            for line in &words::TAILSCALE_REQUIREMENTS[1..] {
                view.blocks.push(Block::Note { text: format!("• {line}") });
            }
        }
    }
    view.blocks.push(Block::Note {
        text: "Creating the server switches Relay to it, and a call you are in ends. Making its first account from your Relay account, and opening an older server kept on this PC, are in the classic Relay window for now.".into(),
    });
    view.actions.push(Action::new("cancel", "Cancel", Variant::Secondary));
    view.actions.push(Action::new("create", "Create server", Variant::Primary));
}

pub(super) fn view(host: &HostSetup) -> FlowView {
    let mut view = FlowView { title: "Create your server".into(), ..Default::default() };
    match &host.step {
        Step::Choose => choose_view(host, &mut view),
        Step::Starting => {
            view.blocks.push(Block::Status { text: "Starting your server…".into(), busy: true });
            view.blocks.push(Block::Note { text: "This takes a few seconds the first time.".into() });
        }
        Step::Account(join) => {
            let mut inner = join::view(join);
            inner.blocks.insert(
                0,
                Block::Note {
                    text: words::summary(words::Choices { protection: host.protection, route: host.route }),
                },
            );
            return inner;
        }
        Step::Sharing { .. } => {
            view.blocks.push(Block::Status { text: "Letting friends connect without extra accounts…".into(), busy: true });
            view.blocks.push(Block::Note { text: words::IROH_DISCLOSURE.into() });
        }
        Step::ShareFailed { error, .. } => {
            view.blocks.push(Block::Warning {
                title: "The connection you chose did not start".into(),
                text: "Relay could not start it. Your server, account and invitations are unchanged.".into(),
            });
            view.blocks.push(Block::Error { text: error.clone() });
            view.actions.push(Action::new("later", "Decide later", Variant::Secondary));
            view.actions.push(Action::new("retry", "Try again", Variant::Primary));
        }
        Step::Ready { tailscale, .. } => {
            view.blocks.push(Block::Success { text: "Your server is ready.".into() });
            if *tailscale {
                view.blocks.push(Block::Text {
                    text: "Next, set up Tailscale so friends can reach it. Open the classic Relay window: it continues with the Tailscale step for this server.".into(),
                });
                view.actions.push(Action::new("done", "Done", Variant::Primary));
            } else {
                view.blocks.push(Block::Text { text: "Invite friends with a link they can open in any chat.".into() });
                view.actions.push(Action::new("done", "Later", Variant::Secondary));
                view.actions.push(Action::new("invite", "Invite friends", Variant::Primary));
            }
        }
    }
    if let Some(error) = &host.error {
        view.blocks.push(Block::Error { text: error.clone() });
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_start_on_the_egui_recommendation_and_take_page_values() {
        let mut host = start();
        let view = view(&host);
        let values: Vec<_> = view
            .fields
            .iter()
            .map(|f| match f {
                Field::Choice { id, value, .. } => (id.as_str(), value.as_str()),
                _ => ("", ""),
            })
            .collect();
        assert_eq!(values, [("protection", "protected"), ("route", "iroh")]);
        assert!(view.actions.iter().any(|a| a.id == "create"));

        host.protection = ProtectionLevel::Open;
        host.route = Choice::Tailscale;
        let view = super::view(&host);
        assert!(view.blocks.iter().any(|b| matches!(b, Block::Note { text } if text.contains("own Tailscale account"))));
    }

    #[test]
    fn unknown_choices_are_refused() {
        let mut host = start();
        assert!(matches!(host.step, Step::Choose));
        let refused = |host: &mut HostSetup, field: &str, value: &str| input(host, field, &Value::from(value)).is_err();
        assert!(refused(&mut host, "protection", "half"));
        assert!(refused(&mut host, "route", "carrier-pigeon"));
        assert!(!refused(&mut host, "route", "tailscale"));
        assert_eq!(host.route, Choice::Tailscale);
    }

    #[test]
    fn ready_offers_invite_only_when_friends_can_connect() {
        let mut host = start();
        host.step = Step::Ready { server_id: "s1".into(), tailscale: false };
        assert!(view(&host).actions.iter().any(|a| a.id == "invite"));
        host.step = Step::Ready { server_id: "s1".into(), tailscale: true };
        assert!(!view(&host).actions.iter().any(|a| a.id == "invite"));
    }
}
