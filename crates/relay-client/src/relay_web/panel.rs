//! The vocabulary Rust uses to describe a panel (a Relay-only settings tab)
//! or one step of a flow (a multi-step dialog) to the new UI. It mirrors
//! `ui/fluxer/relay/state/FlowTypes.ts`; the page draws it with Fluxer's
//! components. Builders for each panel take the same state the egui page
//! reads, so wording and rules stay in one place.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Block {
    Text { text: String },
    Note { text: String },
    Success { text: String },
    Error { text: String },
    Warning { title: String, text: String },
    Status { text: String, busy: bool },
    Code { text: String, copy: Option<String> },
    /// A QR code. `label` says what it is to someone who cannot see it.
    Qr { data: String, label: String },
    Progress { value: f32, text: String },
    Link { text: String, url: String },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Choice {
    pub value: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Field {
    Text { id: String, label: String, value: String, placeholder: Option<String>, max: Option<u32>, error: Option<String> },
    /// The value is never sent back to the page: it is always empty.
    Password { id: String, label: String, value: String, placeholder: Option<String>, max: Option<u32>, error: Option<String> },
    Choice { id: String, label: String, value: String, options: Vec<Choice>, error: Option<String> },
    Check { id: String, label: String, description: Option<String>, value: bool },
    Number { id: String, label: String, value: f64, min: f64, max: f64, step: Option<f64>, unit: Option<String>, default: Option<f64>, disabled: bool },
    Select { id: String, label: String, value: String, options: Vec<Choice> },
}

impl Field {
    pub(crate) fn check(id: &str, label: &str, description: &str, value: bool) -> Self {
        Self::Check { id: id.into(), label: label.into(), description: Some(description.into()), value }
    }

    pub(crate) fn password(id: &str, label: &str, placeholder: &str) -> Self {
        Self::Password { id: id.into(), label: label.into(), value: String::new(), placeholder: Some(placeholder.into()), max: Some(1024), error: None }
    }

    pub(crate) fn id(&self) -> &str {
        match self {
            Self::Text { id, .. }
            | Self::Password { id, .. }
            | Self::Choice { id, .. }
            | Self::Check { id, .. }
            | Self::Number { id, .. }
            | Self::Select { id, .. } => id,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Variant {
    Primary,
    Secondary,
    Danger,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Confirm {
    pub title: String,
    pub body: String,
    pub label: String,
    pub typed: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct OpensFlow {
    pub kind: &'static str,
    pub params: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Action {
    pub id: String,
    pub label: String,
    pub variant: Variant,
    pub enabled: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub busy: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<Confirm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opens_flow: Option<OpensFlow>,
    /// Opens a user-settings tab instead of acting (for example "Open Encryption").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opens_tab: Option<&'static str>,
}

impl Action {
    pub(crate) fn new(id: &str, label: &str, variant: Variant) -> Self {
        Self { id: id.into(), label: label.into(), variant, enabled: true, busy: false, confirm: None, opens_flow: None, opens_tab: None }
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub(crate) fn opens_flow(mut self, kind: &'static str) -> Self {
        self.opens_flow = Some(OpensFlow { kind, params: serde_json::Value::Object(Default::default()) });
        self
    }

    pub(crate) fn opens_tab(mut self, tab: &'static str) -> Self {
        self.opens_tab = Some(tab);
        self
    }

    pub(crate) fn confirm(mut self, title: &str, body: &str, label: &str, typed: Option<&str>) -> Self {
        self.confirm = Some(Confirm { title: title.into(), body: body.into(), label: label.into(), typed: typed.map(Into::into) });
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Badge {
    pub text: String,
    pub tone: &'static str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Row {
    pub id: String,
    pub title: String,
    pub meta: Option<String>,
    pub badge: Option<Badge>,
    pub actions: Vec<Action>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Section {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub advanced: bool,
    pub blocks: Vec<Block>,
    pub fields: Vec<Field>,
    pub actions: Vec<Action>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Row>,
}

impl Section {
    pub(crate) fn new(id: &str, title: &str, description: Option<&str>) -> Self {
        Self { id: id.into(), title: title.into(), description: description.map(Into::into), ..Default::default() }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Notice {
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct PanelView {
    pub sections: Vec<Section>,
    pub notice: Option<Notice>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dirty: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct FlowView {
    pub title: String,
    pub step: Option<String>,
    pub blocks: Vec<Block>,
    pub fields: Vec<Field>,
    pub actions: Vec<Action>,
    pub confirm_close: Option<String>,
}

/// What the "This PC" section of Privacy & safety shows (R59, R60), read
/// from the same preferences the egui Privacy page edits.
pub(crate) struct ThisPc {
    pub remember_session: bool,
    /// False while the preferences file is locked; remembering the login is then hidden, as in egui.
    pub vault_available: bool,
    pub remember_drafts: bool,
    pub outbox_count: usize,
    /// Sends are in flight: clearing saved outgoing messages waits.
    pub sends_pending: bool,
    pub game_activity: bool,
}

/// `panel.get {panel: "this_pc"}`.
pub(crate) fn this_pc(state: &ThisPc) -> PanelView {
    let mut remember = Section::new("relay-this-pc", "This PC", Some("Control what this PC remembers."));
    if state.vault_available {
        remember.fields.push(Field::check(
            "remember_session",
            "Remember my login",
            "Keep this community's session in the Windows credential vault.",
            state.remember_session,
        ));
    }
    remember.fields.push(Field::check(
        "remember_drafts",
        "Remember message drafts",
        "Restore drafts and unconfirmed outgoing messages after restarting Relay. They are protected by Windows for this PC's user account. Turning this off keeps them only until Relay closes.",
        state.remember_drafts,
    ));
    remember.fields.push(Field::check(
        "game_activity",
        "Show the game I'm playing to my friends",
        "Relay compares the names of running programs with a short built-in list of games every 15 seconds. Only the game you choose is shared, only with your accepted friends on the Friends service, and only while it runs. Program lists, file locations and window titles never leave this PC. It stops when you turn this off, go invisible or close Relay (it also lapses about two minutes after it was last renewed).",
        state.game_activity,
    ));

    let mut clear = Section::new(
        "relay-this-pc-clear",
        "Clear drafts and unsent messages on this PC",
        Some("This affects all your communities on this PC. Messages already delivered are kept."),
    );
    clear.advanced = true;
    clear.actions.push(Action::new("clear_drafts", "Clear saved drafts", Variant::Secondary));
    if state.outbox_count > 0 {
        clear.blocks.push(Block::Note {
            text: format!(
                "{} unconfirmed outgoing messages are kept on this PC. Retry them in their original conversations. Removing saved attempts does not delete messages already delivered.",
                state.outbox_count
            ),
        });
        clear.actions.push(
            Action::new("clear_outbox", "Clear saved outgoing messages", Variant::Danger)
                .enabled(!state.sends_pending)
                .confirm(
                    "Clear saved outgoing messages?",
                    "Remove saved outgoing attempts for every community on this PC.",
                    "Clear",
                    None,
                ),
        );
    }
    PanelView { sections: vec![remember, clear], ..Default::default() }
}

/// What the "desktop" panel shows (R63-R66): the egui Advanced page's
/// window behaviour, link previews, reset and About sections.
pub(crate) struct Desktop {
    /// `crate::startup::status()`: None when this copy cannot start with Windows.
    pub startup: Option<(bool, Option<String>)>,
    pub close_to_tray: bool,
    pub tray_available: bool,
    pub host_link_previews: bool,
    pub build_label: String,
    pub build_details: String,
    pub build_json: String,
    /// The current community address as the egui page shows it.
    pub address: String,
}

/// `panel.get {panel: "desktop"}`. Fields: `start_with_windows`,
/// `close_to_tray`, `host_link_previews`. Action: `reset_appearance`.
pub(crate) fn desktop(state: &Desktop) -> PanelView {
    let mut window = Section::new("relay-desktop-window", "Window behavior", Some("Choose when Relay starts and what happens when you close it."));
    if let Some((enabled, error)) = &state.startup {
        window.fields.push(Field::check("start_with_windows", "Start Relay with Windows", "Start quietly in the notification area when you sign in to this PC.", *enabled));
        if let Some(error) = error {
            window.blocks.push(Block::Error { text: error.clone() });
        }
    }
    window.fields.push(Field::check(
        "close_to_tray",
        "Keep Relay running in the background",
        "The close button hides Relay in the notification area (hidden icons). Calls and hosted servers keep running. Right-click its icon and choose Quit Relay to stop everything.",
        state.close_to_tray,
    ));
    if !state.tray_available {
        window.blocks.push(Block::Note { text: "The notification-area icon is unavailable. Closing the window will quit Relay.".into() });
    }
    window.blocks.push(Block::Note { text: "When you quit, the window disappears immediately while your servers finish shutting down in the background.".into() });

    let mut previews = Section::new("relay-desktop-link-previews", "Link Previews", Some("Communities that turn this on fetch a title and picture for links, so your PC never contacts the site."));
    previews.fields.push(Field::Check { id: "host_link_previews".into(), label: "Show link previews from communities".into(), description: None, value: state.host_link_previews });

    let mut reset = Section::new("relay-desktop-reset", "Reset appearance", Some("Appearance, saved community addresses and optional drafts stay on this PC."));
    reset.advanced = true;
    reset.blocks.push(Block::Note { text: "This resets themes, text sizes, message layout and motion preferences.".into() });
    reset.actions.push(Action::new("reset_appearance", "Reset appearance settings", Variant::Secondary).confirm(
        "Reset appearance settings?",
        "This resets themes, text sizes, message layout and motion preferences.",
        "Reset",
        None,
    ));

    let mut about = Section::new("relay-desktop-about", "About Relay", Some("A native Rust desktop app with self-hosted communities."));
    about.advanced = true;
    about.blocks.push(Block::Text { text: state.build_label.clone() });
    about.blocks.push(Block::Code { text: state.build_details.clone(), copy: Some(state.build_json.clone()) });
    about.blocks.push(Block::Link { text: "Emoji artwork: Twemoji (CC BY 4.0)".into(), url: "https://github.com/jdecked/twemoji".into() });
    about.blocks.push(Block::Note { text: "Twemoji by Twitter and contributors / jdecked. Artwork resized and packed for Relay. Unicode 17 data; emoji shortcodes by iamcal/emoji-data (MIT).".into() });
    about.blocks.push(Block::Note { text: "This window shows Fluxer's client (fluxerapp/fluxer, AGPL-3.0-or-later), adapted for Relay.".into() });
    about.blocks.push(Block::Link { text: "Relay source code: GNU AGPL v3 (AGPL-3.0-or-later)".into(), url: "https://github.com/TheBengine/Relay".into() });
    if !state.address.is_empty() {
        about.blocks.push(Block::Note { text: state.address.clone() });
    }
    PanelView { sections: vec![window, previews, reset, about], ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_matches_the_typescript_shapes() {
        let block = serde_json::to_value(Block::Warning { title: "T".into(), text: "x".into() }).unwrap();
        assert_eq!(block, json!({"kind": "warning", "title": "T", "text": "x"}));
        let field = serde_json::to_value(Field::password("p", "Passphrase", "At least 12")).unwrap();
        assert_eq!(field["kind"], "password");
        assert_eq!(field["value"], "");
        let action = serde_json::to_value(Action::new("go", "Go", Variant::Danger).confirm("Sure?", "b", "Yes", Some("RESET"))).unwrap();
        assert_eq!(action, json!({"id": "go", "label": "Go", "variant": "danger", "enabled": true, "confirm": {"title": "Sure?", "body": "b", "label": "Yes", "typed": "RESET"}}));
    }

    #[test]
    fn desktop_hides_start_with_windows_when_unsupported_and_names_licences() {
        let state = Desktop {
            startup: None,
            close_to_tray: true,
            tray_available: false,
            host_link_previews: false,
            build_label: "Relay 1.0.0".into(),
            build_details: "commit abc".into(),
            build_json: "{}".into(),
            address: String::new(),
        };
        let view = serde_json::to_value(desktop(&state)).unwrap();
        let text = view.to_string();
        assert!(!text.contains("start_with_windows"));
        assert!(text.contains("notification-area icon is unavailable"));
        assert!(text.contains("AGPL-3.0-or-later"));
        assert!(text.contains("Twemoji"));
    }

    #[test]
    fn this_pc_hides_login_without_vault_and_waits_for_sends() {
        let state = ThisPc { remember_session: true, vault_available: false, remember_drafts: true, outbox_count: 2, sends_pending: true, game_activity: false };
        let view = serde_json::to_value(this_pc(&state)).unwrap();
        let fields = view["sections"][0]["fields"].as_array().unwrap();
        assert!(fields.iter().all(|f| f["id"] != "remember_session"));
        let clear = &view["sections"][1]["actions"];
        assert_eq!(clear[1]["id"], "clear_outbox");
        assert_eq!(clear[1]["enabled"], false);
        let state = ThisPc { outbox_count: 0, vault_available: true, sends_pending: false, ..state };
        let view = serde_json::to_value(this_pc(&state)).unwrap();
        assert_eq!(view["sections"][1]["actions"].as_array().unwrap().len(), 1);
        assert_eq!(view["sections"][0]["fields"][0]["id"], "remember_session");
    }
}
