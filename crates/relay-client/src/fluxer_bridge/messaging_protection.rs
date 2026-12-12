//! Sending without end-to-end encryption, for the composer's consent bar.
//!
//! A community's owner can announce the `open` mode; nobody's messages go
//! out unencrypted until that person accepts the exact revision announced
//! (`crate::protection`). The acceptance is kept where the classic window
//! keeps it, `open_protection_accepted` on the community in
//! `preferences.json`, so both windows agree, and Relay's core is told again
//! after every start.

use crate::fluxer_bridge::Core;
use crate::network::Command;
use crate::protection::{self, Standing};
use relay_protocol::{CommunityProtection, ProtectionLevel};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

const PREFERENCES: &str = "preferences.json";

#[derive(Default)]
struct State {
    /// Acceptances for communities not saved in the preferences (this run
    /// only).
    unsaved: HashMap<String, Option<u64>>,
    /// `(server, revision)` already told to the core this run.
    told: HashSet<(String, Option<u64>)>,
    /// What the page was last told about each server.
    shown: HashMap<String, Value>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

fn read_preferences(core: &Core) -> Option<Value> {
    let text = std::fs::read_to_string(core.data_dir().join(PREFERENCES)).ok()?;
    serde_json::from_str(&text).ok()
}

/// The revision this person accepted for the community, if any.
fn accepted(core: &Core, server_id: &str) -> Option<u64> {
    if let Some(unsaved) = state(|state| state.unsaved.get(server_id).copied()) {
        return unsaved;
    }
    read_preferences(core)?
        .get("communities")?
        .as_array()?
        .iter()
        .find(|c| c["server_id"].as_str() == Some(server_id))?
        .get("open_protection_accepted")?
        .as_u64()
}

/// Keeps the choice on the community's saved entry; communities that are
/// not saved keep it for this run.
fn store(core: &Core, server_id: &str, revision: Option<u64>) {
    let path = core.data_dir().join(PREFERENCES);
    let mut saved = false;
    if let Some(mut preferences) = read_preferences(core) {
        if let Some(entry) = preferences
            .get_mut("communities")
            .and_then(Value::as_array_mut)
            .and_then(|list| {
                list.iter_mut()
                    .find(|c| c["server_id"].as_str() == Some(server_id))
            })
        {
            entry["open_protection_accepted"] = json!(revision);
            let temporary = path.with_extension("json.tmp");
            saved = serde_json::to_vec_pretty(&preferences)
                .ok()
                .and_then(|bytes| std::fs::write(&temporary, bytes).ok())
                .and_then(|()| std::fs::rename(&temporary, &path).ok())
                .is_some();
        }
    }
    state(|state| {
        if saved {
            state.unsaved.remove(server_id);
        } else {
            state.unsaved.insert(server_id.to_owned(), revision);
        }
    });
}

fn standing_name(standing: Standing) -> &'static str {
    match standing {
        Standing::Protected => "protected",
        Standing::NeedsDecision => "needs_decision",
        Standing::Accepted => "accepted",
    }
}

fn protection_of(core: &Core, server_id: &str) -> Option<CommunityProtection> {
    core.server(server_id).map(|s| s.protection.clone())
}

/// `messaging.protection`: the mode and where this person stands.
pub(super) fn describe(core: &Core, server_id: &str) -> Option<Value> {
    let protection = protection_of(core, server_id)?;
    let accepted = protection::retained_consent(&protection, accepted(core, server_id));
    Some(json!({
        "level": match protection.level {
            ProtectionLevel::Protected => "protected",
            ProtectionLevel::Open => "open",
        },
        "revision": protection.revision,
        "standing": standing_name(protection::standing(&protection, accepted)),
    }))
}

/// Tells the core what this person accepted, once per revision.
fn tell(core: &mut Core, server_id: &str, revision: Option<u64>) -> bool {
    let key = (server_id.to_owned(), revision);
    if state(|state| state.told.contains(&key)) {
        return true;
    }
    let Some(origin) = super::origin(core, server_id) else {
        return false;
    };
    if core
        .on_server(server_id, Command::OpenConsent { origin, revision })
        .is_err()
    {
        return false;
    }
    state(|state| {
        state.told.retain(|(server, _)| server != server_id);
        state.told.insert(key);
    });
    true
}

/// `messaging.allowPlain`: accepts the announced revision.
pub(super) fn allow(core: &mut Core, server_id: &str) -> Option<Value> {
    let protection = protection_of(core, server_id)?;
    if protection.level != ProtectionLevel::Open {
        return describe(core, server_id);
    }
    store(core, server_id, Some(protection.revision));
    tell(core, server_id, Some(protection.revision)).then_some(())?;
    announce(core, server_id);
    describe(core, server_id)
}

/// `messaging.keepEncrypted`: takes the acceptance back.
pub(super) fn keep_encrypted(core: &mut Core, server_id: &str) -> Option<Value> {
    store(core, server_id, None);
    tell(core, server_id, None).then_some(())?;
    announce(core, server_id);
    describe(core, server_id)
}

/// After a start or a new snapshot: an acceptance that still applies is
/// handed to the core again; a spent one is forgotten.
pub(super) fn sync(core: &mut Core, server_id: &str) {
    let Some(protection) = protection_of(core, server_id) else {
        return;
    };
    let stored = accepted(core, server_id);
    let retained = protection::retained_consent(&protection, stored);
    if retained != stored {
        store(core, server_id, retained);
    }
    let value = protection::consent_for(&protection, retained);
    if value.is_some() || state(|state| state.told.iter().any(|(s, _)| s == server_id)) {
        tell(core, server_id, value);
    }
    announce(core, server_id);
}

/// A `messaging.protection` event when the mode or this person's standing
/// changed since the page last heard.
fn announce(core: &mut Core, server_id: &str) {
    let Some(mut value) = describe(core, server_id) else {
        return;
    };
    let changed = state(|state| state.shown.get(server_id) != Some(&value));
    if !changed {
        return;
    }
    state(|state| state.shown.insert(server_id.to_owned(), value.clone()));
    let Some(guild) = core
        .ids()
        .existing(relay_fluxer_bridge::ids::Kind::Community, server_id)
    else {
        return;
    };
    value["guild_id"] = json!(guild.to_string());
    core.deliver(&json!({"kind": "event", "topic": "messaging.protection", "value": value}));
}
