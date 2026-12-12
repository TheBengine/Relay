//! Connections tab for the new UI (`connection.*`, `communities.*`; rows R37, R38).
//!
//! Same rules as the egui Connections page: the iroh-only choice cannot be
//! picked in a copy of Relay without iroh (a saved one is kept and flagged),
//! and saved communities are listed without their connection secrets.

use crate::community::SavedCommunity;
use crate::route_choice::{Capabilities, ConnectionMode, ConnectionPrefs};
use relay_fluxer_bridge::relay_host::ApiError;
use serde_json::{json, Value};

fn mode_name(mode: ConnectionMode) -> Value {
    serde_json::to_value(mode).unwrap_or(Value::Null)
}

fn explanation(mode: ConnectionMode, capabilities: Capabilities) -> &'static str {
    if mode == ConnectionMode::Iroh && !capabilities.iroh {
        "iroh is not included in this copy of Relay. Your saved choice is kept."
    } else if mode == ConnectionMode::PreferIroh && !capabilities.iroh {
        "iroh is not included in this copy. Use a direct address offered by the invitation, or choose Tailscale below."
    } else {
        mode.explanation()
    }
}

/// `connection.get`: the choice for new invitations, with the egui wording.
pub(crate) fn get(prefs: &ConnectionPrefs, capabilities: Capabilities) -> Value {
    let modes: Vec<Value> = ConnectionMode::ALL
        .iter()
        .map(|&mode| {
            json!({
                "value": mode_name(mode),
                "label": mode.label(),
                "explanation": explanation(mode, capabilities),
                "available": !(mode == ConnectionMode::Iroh && !capabilities.iroh),
            })
        })
        .collect();
    json!({
        "mode": mode_name(prefs.mode),
        "modes": modes,
        "allow_plain_public_login": prefs.allow_plain_public_login,
        "saved_choice_unavailable": prefs.mode == ConnectionMode::Iroh && !capabilities.iroh,
    })
}

/// `connection.patch`: `{mode?, allow_plain_public_login?}`. Returns true when
/// something changed, so the caller saves preferences only then.
pub(crate) fn patch(
    prefs: &mut ConnectionPrefs,
    capabilities: Capabilities,
    params: &Value,
) -> Result<bool, ApiError> {
    let Some(object) = params.as_object() else {
        return Err(ApiError::bad_request("Expected an object"));
    };
    let mut next = prefs.clone();
    for (key, value) in object {
        match key.as_str() {
            "mode" => {
                let mode: ConnectionMode = serde_json::from_value(value.clone())
                    .map_err(|_| ApiError::field("mode", "Unknown connection method"))?;
                if mode == ConnectionMode::Iroh && !capabilities.iroh && prefs.mode != mode {
                    return Err(ApiError::field(
                        "mode",
                        "iroh is not included in this copy of Relay.",
                    ));
                }
                next.mode = mode;
            }
            "allow_plain_public_login" => {
                next.allow_plain_public_login = value
                    .as_bool()
                    .ok_or_else(|| ApiError::field(key.clone(), "Expected true or false"))?;
            }
            other => return Err(ApiError::field(other, format!("`{other}` cannot be changed here"))),
        }
    }
    let changed = next != *prefs;
    *prefs = next;
    Ok(changed)
}

/// `communities.list`: saved communities without secrets (no iroh ticket, no token).
pub(crate) fn communities(saved: &[SavedCommunity], current_url: &str) -> Value {
    let list: Vec<Value> = saved
        .iter()
        .map(|community| {
            json!({
                "url": community.url,
                "server_id": community.server_id,
                "name": if community.name.is_empty() { community.url.as_str() } else { community.name.as_str() },
                "username": community.username,
                "connected": community.url == current_url,
                "account_free": community.iroh.is_some(),
            })
        })
        .collect();
    json!({ "communities": list })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iroh_only_cannot_be_picked_without_iroh_but_a_saved_one_is_kept() {
        let without = Capabilities { iroh: false };
        let mut prefs = ConnectionPrefs::default();
        let err = patch(&mut prefs, without, &json!({"mode": "iroh"})).unwrap_err();
        assert_eq!(err.field.as_deref(), Some("mode"));
        assert_eq!(prefs.mode, ConnectionMode::PreferIroh);

        prefs.mode = ConnectionMode::Iroh;
        let value = get(&prefs, without);
        assert_eq!(value["saved_choice_unavailable"], true);
        assert_eq!(value["modes"][4]["available"], false);
        // Re-sending the saved choice is not an error; changing away works.
        assert!(!patch(&mut prefs, without, &json!({"mode": "iroh"})).unwrap());
        assert!(patch(&mut prefs, without, &json!({"mode": "tailscale"})).unwrap());
        assert_eq!(prefs.mode, ConnectionMode::Tailscale);
    }

    #[test]
    fn patch_is_all_or_nothing_and_refuses_unknown_fields() {
        let caps = Capabilities { iroh: true };
        let mut prefs = ConnectionPrefs::default();
        assert!(patch(&mut prefs, caps, &json!({"allow_plain_public_login": true, "offer": []})).is_err());
        assert!(!prefs.allow_plain_public_login);
        assert!(patch(&mut prefs, caps, &json!({"allow_plain_public_login": true})).unwrap());
        assert!(prefs.allow_plain_public_login);
    }

    #[test]
    fn communities_leave_secrets_out() {
        let saved = SavedCommunity {
            url: "https://a.example".into(),
            server_id: "s1".into(),
            name: "Alpha".into(),
            ..Default::default()
        };
        let value = communities(&[saved], "https://a.example");
        let text = value.to_string();
        assert!(text.contains("\"connected\":true"));
        assert!(!text.contains("iroh\":{"));
        assert_eq!(value["communities"][0]["account_free"], false);
    }
}
