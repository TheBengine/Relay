//! "Keep your place" (`flow.open {kind:"keep_place", params:{url}}`): a guest
//! chooses a username and password for one community, as the classic
//! `guest_ui::guest_place_ui`. After that the place is an ordinary account:
//! it is not removed after 30 days and signs in from other PCs.

use super::super::super::{media, Core};
use crate::community::{normalize_url, SavedCommunity};
use crate::network::{Command, CommandOrigin, Update};
use crate::relay_web::panel::{Action, Block, Field, FlowView, Variant};
use relay_fluxer_bridge::relay_host::dispatch::param_str;
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode};
use serde_json::Value;

pub(super) struct KeepPlace {
    origin: CommandOrigin,
    name: String,
    username: String,
    password: String,
    error: Option<String>,
    waiting: bool,
    /// The username the place is kept under, once the server said yes.
    kept: Option<String>,
}

/// Only for a community this window is signed in to as a guest.
pub(super) fn start(core: &mut Core, params: &Value) -> Result<KeepPlace, ApiError> {
    let url = normalize_url(param_str(params, "url")?).map_err(|error| ApiError::field("url", error))?;
    let bootstrap = core
        .servers()
        .iter()
        .find(|b| core.server_url(&b.server_id) == Some(url.as_str()))
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Sign in to this community first."))?;
    if !is_guest(bootstrap, &url) {
        return Err(ApiError::not_available("Your place in this community is already kept."));
    }
    Ok(KeepPlace {
        origin: super::super::origin_of(bootstrap, &url),
        name: bootstrap.server_name.clone(),
        username: String::new(),
        password: String::new(),
        error: None,
        waiting: false,
        kept: None,
    })
}

/// A guest place: the session says so, or (before the next refresh) the
/// saved community still does.
pub(in crate::fluxer_bridge) fn is_guest(bootstrap: &relay_protocol::Bootstrap, url: &str) -> bool {
    if bootstrap.user.role == relay_protocol::GUEST_ROLE {
        let saved: Vec<SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
        // A place kept a moment ago is no longer a guest's, even before the
        // session's role catches up.
        return saved.iter().find(|c| c.url == url).is_none_or(|c| c.guest);
    }
    false
}

pub(super) fn input(flow: &mut KeepPlace, field: &str, value: &Value) -> Result<(), ApiError> {
    let text = || value.as_str().map(str::to_owned).ok_or_else(|| ApiError::field(field, "Expected text."));
    match field {
        "username" => flow.username = text()?,
        "password" => flow.password = text()?,
        _ => return Err(ApiError::field("field", "This step has nothing to fill in.")),
    }
    Ok(())
}

/// `Ok(true)` closes the dialog.
pub(super) fn action(core: &mut Core, flow: &mut KeepPlace, action: &str) -> Result<bool, ApiError> {
    match action {
        "keep" if !flow.waiting && flow.kept.is_none() => {
            let username = flow.username.trim().to_owned();
            if username.is_empty() {
                flow.error = Some("Choose a username.".into());
                return Ok(false);
            }
            if flow.password.chars().count() < 10 {
                flow.error = Some("Use at least 10 characters for the password.".into());
                return Ok(false);
            }
            let command = Command::GuestKeep {
                origin: flow.origin.clone(),
                username,
                // Kept until the server accepts it: the page still shows it.
                password: flow.password.clone(),
            };
            core.send(command).map_err(|refused| {
                let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
                ApiError::new(ErrorCode::Busy, message)
            })?;
            flow.error = None;
            flow.waiting = true;
            Ok(false)
        }
        "keep" => Ok(false),
        "cancel" | "done" => Ok(true),
        _ => Err(ApiError::field("action", "Unknown button.")),
    }
}

/// `(changed, close)`.
pub(super) fn on_update(flow: &mut KeepPlace, update: &Update) -> (bool, bool) {
    if !flow.waiting {
        return (false, false);
    }
    match update {
        Update::GuestKept { origin, user } if *origin == flow.origin => {
            flow.waiting = false;
            let mut saved: Vec<SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
            if let Some(entry) = saved.iter_mut().find(|c| c.url == origin.url) {
                entry.guest = false;
                entry.username = user.username.clone();
                if let Err(error) = media::prefs_set("communities", &saved) {
                    log_line!("bridge", "could not save the kept place: {error}");
                }
            }
            flow.password.clear();
            flow.kept = Some(user.username.clone());
            (true, false)
        }
        Update::Error(error) => {
            flow.waiting = false;
            flow.error = Some(error.clone());
            (true, false)
        }
        _ => (false, false),
    }
}

pub(super) fn view(flow: &KeepPlace) -> FlowView {
    let mut view = FlowView { title: "Keep your place".into(), ..Default::default() };
    if let Some(username) = &flow.kept {
        view.blocks.push(Block::Success { text: format!("Your place in {} is kept.", flow.name) });
        view.blocks.push(Block::Text { text: format!("Next time, sign in as {username} with your new password.") });
        view.actions.push(Action::new("done", "Done", Variant::Primary));
        return view;
    }
    view.blocks.push(Block::Text {
        text: format!(
            "You joined {} as a guest. Choose a username and password to keep your place and sign in from other PCs.",
            flow.name
        ),
    });
    view.blocks.push(Block::Note { text: "Unused guest places are removed after 30 days.".into() });
    if let Some(error) = &flow.error {
        view.blocks.push(Block::Error { text: error.clone() });
    }
    view.fields.push(Field::Text {
        id: "username".into(),
        label: "Username".into(),
        value: flow.username.clone(),
        placeholder: None,
        max: Some(32),
        error: None,
    });
    view.fields.push(Field::password("password", "Password", "Use at least 10 characters."));
    view.actions.push(Action::new("cancel", "Not now", Variant::Secondary));
    view.actions.push(
        Action::new("keep", if flow.waiting { "Keeping…" } else { "Keep my place" }, Variant::Primary).enabled(!flow.waiting),
    );
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow() -> KeepPlace {
        KeepPlace {
            origin: CommandOrigin { url: "https://relay.example".into(), server_id: "s".into(), user_id: "u".into() },
            name: "Friends".into(),
            username: String::new(),
            password: String::new(),
            error: None,
            waiting: true,
            kept: None,
        }
    }

    #[test]
    fn a_refusal_shows_the_error_and_lets_the_guest_try_again() {
        let mut flow = flow();
        assert_eq!(on_update(&mut flow, &Update::Error("That username is taken.".into())), (true, false));
        assert!(!flow.waiting);
        let view = view(&flow);
        assert!(view.blocks.iter().any(|b| matches!(b, Block::Error { text } if text == "That username is taken.")));
        assert!(view.actions.iter().any(|a| a.id == "keep"));
    }

    #[test]
    fn a_kept_place_names_the_new_sign_in() {
        let mut flow = flow();
        let user: relay_protocol::User = serde_json::from_value(serde_json::json!({
            "id": "u", "username": "bo", "role": "member"
        }))
        .expect("user");
        let kept = Update::GuestKept { origin: flow.origin.clone(), user };
        assert_eq!(on_update(&mut flow, &kept), (true, false));
        let view = view(&flow);
        assert_eq!(flow.kept.as_deref(), Some("bo"));
        assert!(view.blocks.iter().any(|b| matches!(b, Block::Text { text } if text.contains("sign in as bo"))));
        assert!(view.fields.is_empty());
    }
}
