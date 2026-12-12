//! Rust-described panels (`panel.get`, `panel.input`, `panel.action`) for the
//! Relay sections that live on this PC: This PC (in Privacy), Desktop and
//! About (in Advanced) and Help. Each view is built by the same builder the
//! tests check (`crate::relay_web::panel`, `help_web_panel`), from the
//! preferences `relay-web` shares through `super::super::media`.
//!
//! Parts whose machinery does not run in this window yet are left out of the
//! view instead of offered and refused: clearing drafts and saved sends
//! (drafts belong to the messaging area here), game activity (its scanner
//! runs in the classic window only), Start with Windows (registered for the
//! classic window) and Reset appearance (Fluxer's own Appearance tab applies).

use super::super::{media, Core};
use crate::relay_web::panel::{self, Action, Block, Desktop, Field, PanelView, ThisPc, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode};
use relay_protocol::{Bootstrap, PERMISSION_INVITES};
use serde_json::{json, Value};

/// Preferences that default to on when missing (`default_remember_drafts` in egui).
fn pref_on(key: &str) -> bool {
    media::prefs_get::<bool>(key).unwrap_or(true)
}

fn this_pc() -> PanelView {
    let state = ThisPc {
        remember_session: pref_on("remember_session"),
        vault_available: true,
        remember_drafts: pref_on("remember_drafts"),
        outbox_count: 0,
        sends_pending: false,
        game_activity: false,
    };
    let mut view = panel::this_pc(&state);
    view.sections.retain(|section| section.id != "relay-this-pc-clear");
    for section in &mut view.sections {
        section.fields.retain(|field| field.id() != "game_activity");
    }
    view
}

fn desktop(address: &str) -> PanelView {
    let build = crate::build_metadata::current();
    let state = Desktop {
        startup: None,
        close_to_tray: pref_on("close_to_tray"),
        // The relay-web window has no notification-area icon yet.
        tray_available: false,
        host_link_previews: pref_on("host_link_previews"),
        build_label: build.label(),
        build_details: build.details(),
        build_json: build.json().to_string(),
        address: address.to_owned(),
    };
    let mut view = panel::desktop(&state);
    view.sections.retain(|section| section.id != "relay-desktop-reset");
    // Which window Relay opens at start (`web_shell::preferred` reads it).
    let classic = media::prefs_get::<bool>(CLASSIC_UI).unwrap_or(false);
    if let Some(window) = view.sections.iter_mut().find(|section| section.id == "relay-desktop-window") {
        window.fields.push(Field::Check {
            id: CLASSIC_UI.into(),
            label: "Use the classic interface".into(),
            description: Some("Relay opens in the earlier window from the next start. Turn it off there under Settings, then start Relay again to come back.".into()),
            value: classic,
        });
        if classic {
            window.blocks.push(Block::Note { text: "Start Relay again to open the classic interface.".into() });
            window.actions.push(Action::new(QUIT, "Quit Relay now", Variant::Secondary));
        }
    }
    view
}

/// The top-level preference that picks the classic window at start.
const CLASSIC_UI: &str = "classic_ui";
const QUIT: &str = "quit_for_classic";

/// `panel.action` on Desktop: "Quit Relay now" after choosing the classic
/// interface. The person starts Relay again themselves.
pub(super) fn desktop_action(core: &mut Core, params: &Value) -> Result<PanelView, ApiError> {
    let action = params.get("action").and_then(Value::as_str).unwrap_or_default();
    if action != QUIT || !media::prefs_get::<bool>(CLASSIC_UI).unwrap_or(false) {
        return Err(ApiError::field("action", "This button is not available now."));
    }
    core.quit();
    Ok(desktop(""))
}

fn help(community: Option<&Bootstrap>) -> PanelView {
    let signed_in = community.is_some();
    let can_invite = community.is_some_and(|b| b.has_permission(PERMISSION_INVITES));
    PanelView {
        sections: crate::app::help_ui::getting_started(signed_in, can_invite),
        ..Default::default()
    }
}

/// The current view of a panel, or `not_available` for one not built yet.
pub(super) fn get(core: &Core, panel_id: &str, community: Option<&str>) -> Result<PanelView, ApiError> {
    let chosen = super::selected(core, community);
    match panel_id {
        "this_pc" => Ok(this_pc()),
        "desktop" => Ok(desktop(chosen.map(|(_, url)| url).unwrap_or_default())),
        "help" => Ok(help(chosen.map(|(b, _)| b))),
        other if relay_fluxer_bridge::relay_host::methods::PANELS.iter().any(|(id, _, _)| *id == other) => {
            Err(ApiError::not_available("This page is not available in this version of Relay yet."))
        }
        _ => Err(ApiError::field("panel", "Unknown panel.")),
    }
}

/// Fields that are a plain on/off preference, per panel.
const SWITCHES: &[(&str, &str)] = &[
    ("this_pc", "remember_session"),
    ("this_pc", "remember_drafts"),
    ("desktop", "close_to_tray"),
    ("desktop", "host_link_previews"),
    ("desktop", CLASSIC_UI),
];

/// `panel.input {panel, field, value}`: answers the new view.
pub(super) fn input(core: &Core, panel_id: &str, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default();
    if !SWITCHES.contains(&(panel_id, field)) {
        return Err(ApiError::field("field", "This setting cannot be changed here."));
    }
    let value = params
        .get("value")
        .and_then(Value::as_bool)
        .ok_or_else(|| ApiError::field(field, "Expected on or off."))?;
    media::prefs_set(field, &value).map_err(|error| ApiError::new(ErrorCode::Failed, format!("Could not save: {error}")))?;
    get(core, panel_id, community)
}

/// The event that tells open copies of a panel to redraw.
pub(super) fn event(panel_id: &str, guild_id: Option<&str>, view: &PanelView) -> Value {
    json!({ "panel": panel_id, "guild_id": guild_id, "view": view })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(view: &PanelView) -> (Vec<String>, Vec<String>) {
        let sections = view.sections.iter().map(|s| s.id.clone()).collect();
        let fields = view.sections.iter().flat_map(|s| s.fields.iter().map(|f| f.id().to_owned())).collect();
        (sections, fields)
    }

    #[test]
    fn this_pc_offers_only_what_runs_in_this_window() {
        let (sections, fields) = ids(&this_pc());
        assert_eq!(sections, ["relay-this-pc"]);
        assert_eq!(fields, ["remember_session", "remember_drafts"]);
        for (panel, field) in SWITCHES.iter().filter(|(panel, _)| *panel == "this_pc") {
            assert!(fields.iter().any(|f| f == field), "{panel}.{field}");
        }
    }

    #[test]
    fn desktop_leaves_out_startup_and_the_egui_appearance_reset() {
        let (sections, fields) = ids(&desktop("http://127.0.0.1:1"));
        assert!(!sections.iter().any(|s| s == "relay-desktop-reset"));
        assert!(sections.iter().any(|s| s == "relay-desktop-about"));
        assert_eq!(fields, ["close_to_tray", "classic_ui", "host_link_previews"]);
    }
}
