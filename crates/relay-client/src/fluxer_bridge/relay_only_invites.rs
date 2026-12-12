//! The Invites panel (`panel: "invites"`, gap G7), shown at the top of
//! Server settings > Invites: the owner's switch for joining with only a name
//! (`Command::GuestAccess`). Administrators only, matching the classic tab.

use super::super::Core;
use crate::network::{Command, Update};
use crate::relay_web::panel::{Block, Field, PanelView, Section};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use relay_protocol::{Bootstrap, PERMISSION_ADMIN};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

pub(super) const PANEL: &str = "invites";

#[derive(Default)]
struct InviteAccess {
    guild_id: Option<String>,
    /// Current server answer for `guest_access`. `None` while loading.
    enabled: Option<bool>,
    asked: bool,
    error: Option<String>,
}

thread_local! {
    static ACCESS: RefCell<HashMap<String, InviteAccess>> = RefCell::new(HashMap::new());
}

fn view(bootstrap: &Bootstrap, state: &InviteAccess) -> PanelView {
    if !bootstrap.has_permission(PERMISSION_ADMIN) {
        return PanelView::default();
    }
    let mut section = Section::new(
        "relay-invites-guests",
        "Guest access",
        Some("Control whether people with an invitation can join without creating a password."),
    );
    if let Some(error) = &state.error {
        section.blocks.push(Block::Error { text: error.clone() });
    }
    match state.enabled {
        Some(on) => {
            section.fields.push(Field::check(
                "guest_access",
                "Let people join with only a name",
                "They still need an invitation. Guests are labelled and cannot invite others.",
                on,
            ));
        }
        None => {
            section.blocks.push(Block::Status {
                text: "Checking guest access…".into(),
                busy: true,
            });
        }
    }
    PanelView {
        sections: vec![section],
        ..Default::default()
    }
}

fn chosen(core: &Core, community: Option<&str>) -> Result<(Bootstrap, String), ApiError> {
    let (bootstrap, url) = super::selected(core, community)
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    Ok((bootstrap.clone(), url.to_owned()))
}

fn send(core: &mut Core, server_id: &str, command: Command) -> Result<(), ApiError> {
    core.on_server(server_id, command).map_err(|refused| {
        let message = refused
            .body
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Relay is busy. Try again.");
        ApiError::new(ErrorCode::Busy, message)
    })
}

pub(super) fn get(
    core: &mut Core,
    community: Option<&str>,
    guild_id: Option<&str>,
) -> Result<PanelView, ApiError> {
    let (bootstrap, url) = chosen(core, community)?;
    if !bootstrap.has_permission(PERMISSION_ADMIN) {
        return Ok(PanelView::default());
    }
    let mut state = ACCESS.with(|all| all.borrow_mut().remove(&url)).unwrap_or_default();
    state.guild_id = guild_id.map(str::to_owned);
    if state.enabled.is_none() && !state.asked {
        let origin = super::origin_of(&bootstrap, &url);
        match send(core, &bootstrap.server_id, Command::GuestAccess { origin, set: None }) {
            Ok(()) => {
                state.asked = true;
                state.error = None;
            }
            Err(error) => state.error = Some(error.message),
        }
    }
    let out = view(&bootstrap, &state);
    ACCESS.with(|all| all.borrow_mut().insert(url, state));
    Ok(out)
}

pub(super) fn input(
    core: &mut Core,
    community: Option<&str>,
    params: &Value,
) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default();
    let Some(on) = params
        .get("value")
        .and_then(Value::as_bool)
        .filter(|_| field == "guest_access")
    else {
        return Err(ApiError::field("field", "Unknown setting."));
    };
    let (bootstrap, url) = chosen(core, community)?;
    if !bootstrap.has_permission(PERMISSION_ADMIN) {
        return Err(ApiError::not_available("Only administrators can change guest access."));
    }
    let mut state = ACCESS.with(|all| all.borrow_mut().remove(&url)).unwrap_or_default();
    let origin = super::origin_of(&bootstrap, &url);
    match send(
        core,
        &bootstrap.server_id,
        Command::GuestAccess {
            origin,
            set: Some(on),
        },
    ) {
        Ok(()) => {
            state.enabled = Some(on);
            state.asked = true;
            state.error = None;
        }
        Err(error) => {
            state.error = Some(error.message.clone());
            ACCESS.with(|all| all.borrow_mut().insert(url, state));
            return Err(error);
        }
    }
    let out = view(&bootstrap, &state);
    ACCESS.with(|all| all.borrow_mut().insert(url, state));
    Ok(out)
}

pub(super) fn on_update(core: &mut Core, update: &Update) {
    let Update::GuestAccess { origin, enabled } = update else {
        return;
    };
    let url = &origin.url;
    let found = ACCESS.with(|all| {
        let mut all = all.borrow_mut();
        let state = all.entry(url.clone()).or_default();
        state.enabled = Some(*enabled);
        state.asked = true;
        state.error = None;
        state.guild_id.clone()
    });
    let Some(bootstrap) = core
        .servers()
        .iter()
        .find(|b| core.server_url(&b.server_id) == Some(url.as_str()))
        .cloned()
    else {
        return;
    };
    let panel_view = ACCESS.with(|all| {
        all.borrow()
            .get(url)
            .map(|state| view(&bootstrap, state))
    });
    if let Some(panel_view) = panel_view {
        crate::fluxer_bridge::relay_only::i18n::deliver(
            core,
            &Outgoing::event("panel", super::panels::event(PANEL, found.as_deref(), &panel_view))
                .to_json(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admins_see_guest_switch_and_members_see_nothing() {
        let mut admin = Bootstrap::default();
        admin.user.role = "admin".into();
        let loading = view(&admin, &InviteAccess::default());
        assert_eq!(loading.sections.len(), 1);
        assert!(loading.sections[0].fields.is_empty());

        let ready = view(
            &admin,
            &InviteAccess {
                enabled: Some(true),
                asked: true,
                ..Default::default()
            },
        );
        assert_eq!(ready.sections[0].fields.len(), 1);
        assert_eq!(ready.sections[0].fields[0].id(), "guest_access");

        let member = Bootstrap::default();
        assert!(view(&member, &InviteAccess::default()).sections.is_empty());
    }
}
