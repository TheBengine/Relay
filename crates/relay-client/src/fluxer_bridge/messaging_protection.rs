//! Sending without end-to-end encryption, for the composer's consent bar.
//!
//! A community's owner can announce the `open` mode; nobody's messages go
//! out unencrypted until that person accepts the exact revision announced
//! (`crate::protection`). The acceptance is kept where the classic window
//! keeps it, `open_protection_accepted` on the community in
//! `preferences.json`, so both windows and the Encryption tab agree. Handing
//! the stored choice to the core after a start is the Relay-only features
//! area's job (`e2ee.open_mode.*`).

use crate::fluxer_bridge::Core;
use crate::network::Command;
use crate::protection::{self, Standing};
use relay_protocol::{CommunityProtection, ProtectionLevel};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
struct State {
    /// Acceptances for communities not saved in the preferences (this run
    /// only).
    unsaved: HashMap<String, Option<u64>>,
    /// What the page was last told about each server.
    shown: HashMap<String, Value>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

/// The saved communities, through the bridge's one copy of the preferences
/// (`media`), so a write here and a write there never undo each other.
fn communities() -> Option<Value> {
    crate::fluxer_bridge::media::prefs_get::<Value>("communities")
}

/// The revision this person accepted for the community, if any.
fn accepted(server_id: &str) -> Option<u64> {
    if let Some(unsaved) = state(|state| state.unsaved.get(server_id).copied()) {
        return unsaved;
    }
    communities()?
        .as_array()?
        .iter()
        .find(|c| c["server_id"].as_str() == Some(server_id))?
        .get("open_protection_accepted")?
        .as_u64()
}

/// Keeps the choice on the community's saved entry; communities that are
/// not saved keep it for this run.
fn store(server_id: &str, revision: Option<u64>) {
    let mut saved = false;
    if let Some(mut list) = communities() {
        if let Some(entry) = list.as_array_mut().and_then(|list| {
            list.iter_mut()
                .find(|c| c["server_id"].as_str() == Some(server_id))
        }) {
            entry["open_protection_accepted"] = json!(revision);
            saved = crate::fluxer_bridge::media::prefs_set("communities", &list).is_ok();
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
    let accepted = protection::retained_consent(&protection, accepted(server_id));
    Some(json!({
        "level": match protection.level {
            ProtectionLevel::Protected => "protected",
            ProtectionLevel::Open => "open",
        },
        "revision": protection.revision,
        "standing": standing_name(protection::standing(&protection, accepted)),
    }))
}

/// This person agreed to send without end-to-end encryption there.
pub(super) fn sends_plain(core: &Core, server_id: &str) -> bool {
    protection_of(core, server_id).is_some_and(|protection| {
        // Asked for every message, and hardly any community is open.
        protection.level == ProtectionLevel::Open
            && protection::standing(
                &protection,
                protection::retained_consent(&protection, accepted(server_id)),
            ) == Standing::Accepted
    })
}

/// Tells the core what this person just chose. Not deduplicated: the
/// Encryption tab (e2ee.open_mode.accept) can change the choice in between.
fn tell(core: &mut Core, server_id: &str, revision: Option<u64>) -> bool {
    let Some(origin) = super::origin(core, server_id) else {
        return false;
    };
    let told = core
        .on_server(server_id, Command::OpenConsent { origin, revision })
        .is_ok();
    if told {
        // The Encryption tab shows the same choice and reloads on this.
        core.deliver(&json!({"kind": "event", "topic": "e2ee", "value": null}));
    }
    told
}

/// `messaging.allowPlain`: accepts the announced revision.
pub(super) fn allow(core: &mut Core, server_id: &str) -> Option<Value> {
    let protection = protection_of(core, server_id)?;
    if protection.level != ProtectionLevel::Open {
        return describe(core, server_id);
    }
    store(server_id, Some(protection.revision));
    tell(core, server_id, Some(protection.revision)).then_some(())?;
    announce(core, server_id);
    describe(core, server_id)
}

/// `messaging.keepEncrypted`: takes the acceptance back.
pub(super) fn keep_encrypted(core: &mut Core, server_id: &str) -> Option<Value> {
    store(server_id, None);
    tell(core, server_id, None).then_some(())?;
    announce(core, server_id);
    describe(core, server_id)
}

/// After a start or a new snapshot: the page hears the standing.
pub(super) fn sync(core: &mut Core, server_id: &str) {
    // The stored choice and Command::OpenConsent on connect belong to the
    // Relay-only features area (e2ee.open_mode.*), as egui's
    // sync_open_consent; here the page only hears the standing.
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
