//! Encryption page for the new UI (`e2ee.*` on the Relay-only channel).
//!
//! Everything here reads the same `CryptoUiStatus` the egui Encryption page
//! reads, and reuses that page's rules (summary, people grouping, notices,
//! pasted code check), so both UIs say the same thing. Only public
//! information leaves Rust: names, device ids, fingerprints (security codes)
//! and safety numbers. Key material never does.
//!
//! The actions return the same `network::Command` the egui page sends.

use crate::app::encryption_ui::{
    approval_matches, encryption_summary, fingerprint_matches, people_and_devices,
    trust_notice_text, EncryptionSummary,
};
use crate::e2ee::{CryptoPeerStatus, CryptoUiStatus, TrustNoticeKind};
use crate::network::{Command, CommandOrigin};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode};
use serde_json::{json, Value};

/// What the Encryption page looks at, gathered by the wiring from the app state.
pub(crate) struct E2eeView<'a> {
    pub status: &'a CryptoUiStatus,
    /// A community is selected and signed in.
    pub connected: bool,
    /// The selected community runs without end-to-end encryption.
    pub open_mode: bool,
    /// The server announces `e2ee_mls_v1`.
    pub compatible_server: bool,
    /// Own account id in the selected community.
    pub account: &'a str,
    /// Selected community (server) id.
    pub community: &'a str,
}

fn tone_of(summary: &EncryptionSummary) -> &'static str {
    match summary {
        EncryptionSummary::NeedsAttention
        | EncryptionSummary::Unsupported
        | EncryptionSummary::NeedsReview { .. } => "bad",
        EncryptionSummary::NotReady => "muted",
        EncryptionSummary::NoOtherDevices | EncryptionSummary::Protected { .. } => "good",
    }
}

/// Title and description of the summary card, word for word from the egui page.
fn summary_text(summary: &EncryptionSummary, open: bool) -> (String, String) {
    match summary {
        EncryptionSummary::NeedsAttention => (
            "Encryption needs attention".into(),
            if open { "For a protected conversation, open Advanced for details. For an open-mode call, follow the message in the call and use Try again; device approval is not required." }
            else { "Retry the affected conversation or call. If it still cannot connect, open Advanced for details and the next step." }.into(),
        ),
        EncryptionSummary::Unsupported => (
            if open { "Protected conversations are unavailable" } else { "Encryption is unavailable" }.into(),
            if open { "Protected messages need a compatible Relay version. Open-mode calls use the server's choice above and do not need device approval." }
            else { "This server needs a compatible Relay version. Sending messages and starting calls stay unavailable until encryption is ready." }.into(),
        ),
        EncryptionSummary::NotReady => (
            if open { "No protected device loaded" } else { "Encryption is not ready" }.into(),
            if open { "You can accept this server's open mode and use its calls without a protected device. Earlier encrypted messages still need their original keys." }
            else { "Your device is not ready for protected conversations yet. Refresh to check again; details are available under Advanced." }.into(),
        ),
        EncryptionSummary::NoOtherDevices => (
            "Messages are end-to-end encrypted".into(),
            "When other people join, Relay sets up encryption with them automatically. There is nothing to do.".into(),
        ),
        EncryptionSummary::NeedsReview { people } => (
            match people { 1 => "A security code changed".into(), n => format!("Security codes changed · {n} people") },
            "You verified these people before, so Relay waits for you before trusting their new code. Accept it, or compare codes with them first.".into(),
        ),
        EncryptionSummary::Protected { people, verified } => (
            "Messages are end-to-end encrypted".into(),
            match (people, verified) {
                (_, 0) => "Relay set up encryption with everyone automatically. To be sure you are talking to the right person, compare security codes with them. This is optional.".into(),
                (p, v) if p == v => format!("You verified all {p} people by comparing security codes."),
                (p, v) => format!("You verified {v} of {p} people by comparing security codes. Comparing is optional."),
            },
        ),
    }
}

/// `e2ee.status`: the summary card, notices, own code and the Advanced details.
pub(crate) fn status(view: &E2eeView) -> Value {
    let status = view.status;
    if !view.connected {
        return json!({
            "connected": false,
            "open_mode": false,
            "heading": "Check the devices you trust with private messages and calls.",
        });
    }
    let summary = encryption_summary(status, view.compatible_server);
    let (title, description) = summary_text(&summary, view.open_mode);
    let own_valid = fingerprint_matches(&status.own_fingerprint, &status.own_fingerprint);
    let card = (own_valid && !view.community.is_empty()).then(|| {
        serde_json::to_string_pretty(&json!({
            "relay_device_check": 1,
            "community": view.community,
            "account": view.account,
            "device": status.own_device_id,
            "security_code": status.own_fingerprint,
        }))
        .unwrap_or_default()
    });
    let notices: Vec<Value> = status
        .notices
        .iter()
        .map(|notice| {
            let name = status
                .peers
                .iter()
                .find(|peer| peer.user_id == notice.user_id)
                .map(|peer| peer.name.as_str())
                .unwrap_or("Someone");
            let (title, body) = trust_notice_text(notice, name);
            json!({
                "device_id": notice.device_id,
                "user_id": notice.user_id,
                "kind": match notice.kind {
                    TrustNoticeKind::CodeChanged => "code_changed",
                    TrustNoticeKind::NewOwnDevice => "new_own_device",
                },
                "title": title,
                "body": body,
            })
        })
        .collect();
    let (people, verified, review) = match summary {
        EncryptionSummary::Protected { people, verified } => (people, verified, 0),
        EncryptionSummary::NeedsReview { people } => (0, 0, people),
        _ => (0, 0, 0),
    };
    json!({
        "connected": true,
        "open_mode": view.open_mode,
        "heading": if view.open_mode {
            "Review this server's choice and your encrypted history."
        } else {
            "Check the devices you trust with private messages and calls."
        },
        "summary": {
            "kind": summary_kind(&summary),
            "tone": tone_of(&summary),
            "title": title,
            "description": description,
            "people": people,
            "verified": verified,
            "review": review,
            "can_show_own_code": matches!(summary, EncryptionSummary::NeedsReview { .. } | EncryptionSummary::Protected { .. }),
        },
        "problem": status.problem,
        "detail": (!status.status.is_empty()).then_some(status.status.as_str()),
        "own": {
            "device_id": status.own_device_id,
            "security_code": own_valid.then_some(status.own_fingerprint.as_str()),
            "card": card,
        },
        "notices": notices,
        "history": status.history.as_ref().map(|usage| json!({
            "archived_bytes": usage.archived_bytes,
            "byte_limit": usage.byte_limit,
            "segments": usage.segments,
            "segment_limit": usage.segment_limit,
            "records": usage.records,
        })),
    })
}

fn summary_kind(summary: &EncryptionSummary) -> &'static str {
    match summary {
        EncryptionSummary::NeedsAttention => "needs_attention",
        EncryptionSummary::Unsupported => "unsupported",
        EncryptionSummary::NotReady => "not_ready",
        EncryptionSummary::NoOtherDevices => "no_other_devices",
        EncryptionSummary::NeedsReview { .. } => "needs_review",
        EncryptionSummary::Protected { .. } => "protected",
    }
}

fn device_json(status: &CryptoUiStatus, peer: &CryptoPeerStatus, index: usize, name: &str) -> Value {
    let via_invitation = status.via_invitation.contains(&peer.device_id);
    let (label, tone) = if peer.needs_review && peer.changed {
        ("Security code changed · nothing is shared with the new code yet", "bad")
    } else if peer.needs_review {
        ("New device · nothing is shared with it yet", "bad")
    } else if peer.verified && via_invitation {
        ("Verified via invitation", "good")
    } else if peer.verified {
        ("Verified", "good")
    } else {
        ("Encrypted · not verified", "muted")
    };
    let note = if peer.verified && via_invitation {
        Some("Approved through the one-time invitation you shared or received. Compare the safety number any time to confirm it yourself.".to_owned())
    } else if !peer.verified && status.invitation_unconfirmed.contains(&peer.device_id) {
        Some("The invitation proof for this device could not be confirmed. Compare security codes to verify it.".to_owned())
    } else if peer.needs_review {
        Some(format!("You verified {name} before. This is usually a new PC or a reinstalled app, but it could also be someone else. Accept the new code, or compare it with {name} first."))
    } else {
        None
    };
    json!({
        "index": index + 1,
        "device_id": peer.device_id,
        "security_code": fingerprint_matches(&peer.fingerprint, &peer.fingerprint).then_some(peer.fingerprint.as_str()),
        "label": label,
        "tone": tone,
        "note": note,
        "verified": peer.verified,
        "needs_review": peer.needs_review,
        "changed": peer.changed,
    })
}

/// `e2ee.people`: other people's devices, grouped and sorted like the egui page.
pub(crate) fn people(view: &E2eeView) -> Value {
    let status = view.status;
    let list: Vec<Value> = people_and_devices(&status.peers)
        .into_iter()
        .map(|person| {
            let review = person.needs_review();
            let verified = person.verified();
            let (label, tone) = if review {
                ("Security code changed · your decision", "bad")
            } else if verified {
                if person.devices.iter().any(|peer| status.via_invitation.contains(&peer.device_id)) {
                    ("Verified · invitation used", "good")
                } else {
                    ("Verified", "good")
                }
            } else {
                ("Encrypted · not verified", "muted")
            };
            json!({
                "user_id": person.user_id,
                "name": person.name,
                "label": label,
                "tone": tone,
                "needs_review": review,
                "verified": verified,
                "action": if review { "Review" } else if verified { "Devices" } else { "Verify" },
                "devices": person.devices.iter().enumerate()
                    .map(|(index, peer)| device_json(status, peer, index, person.name))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({ "people": list })
}

/// `e2ee.devices`: own devices on this account, for Advanced → revoke.
pub(crate) fn devices(view: &E2eeView) -> Value {
    let status = view.status;
    let list: Vec<Value> = status
        .own_devices
        .iter()
        .filter(|device| device.user_id == view.account)
        .map(|device| {
            let current = device.device_id == status.own_device_id;
            json!({
                "device_id": device.device_id,
                "security_code": fingerprint_matches(&device.fingerprint, &device.fingerprint).then_some(device.fingerprint.as_str()),
                "current": current,
                "label": if current { "This Device" } else { "Another Device on Your Account" },
            })
        })
        .collect();
    let identities: Vec<Value> = people_and_devices(&status.peers)
        .into_iter()
        .flat_map(|person| {
            person.devices.iter().enumerate().map(move |(index, peer)| {
                json!({
                    "name": person.name,
                    "index": index + 1,
                    "user_id": peer.user_id,
                    "device_id": peer.device_id,
                    "security_code": fingerprint_matches(&peer.fingerprint, &peer.fingerprint).then_some(peer.fingerprint.as_str()),
                })
            }).collect::<Vec<_>>()
        })
        .collect();
    json!({ "own": list, "identities": identities, "current_device_id": status.own_device_id })
}

fn param<'a>(params: &'a Value, name: &str) -> Result<&'a str, ApiError> {
    params
        .get(name)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty() && value.len() <= 4096)
        .ok_or_else(|| ApiError::field(name, format!("`{name}` is missing")))
}

/// `e2ee.verify.get`: the safety numbers to read aloud with one person,
/// one entry per device of theirs. `device_id` narrows it to one device.
pub(crate) fn verify_get(view: &E2eeView, params: &Value) -> Result<Value, ApiError> {
    let user_id = param(params, "user_id")?;
    let only = params.get("device_id").and_then(Value::as_str);
    let people = people_and_devices(&view.status.peers);
    let person = people
        .iter()
        .find(|person| person.user_id == user_id)
        .ok_or_else(|| ApiError::not_available("No encryption device of this person is known in this community yet."))?;
    let devices: Vec<Value> = person
        .devices
        .iter()
        .enumerate()
        .filter(|(_, peer)| only.is_none_or(|id| id == peer.device_id))
        .map(|(index, peer)| {
            let rows = crate::safety_number::safety_number(&view.status.own_fingerprint, &peer.fingerprint)
                .map(|number| crate::safety_number::rows(&number));
            json!({
                "index": index + 1,
                "device_id": peer.device_id,
                "fingerprint": peer.fingerprint,
                "rows": rows,
                "verified": peer.verified,
                "needs_review": peer.needs_review,
            })
        })
        .collect();
    if devices.is_empty() {
        return Err(ApiError::not_available("This device is no longer listed. Refresh devices and try again."));
    }
    Ok(json!({ "user_id": person.user_id, "name": person.name, "devices": devices }))
}

/// The listed device the page means, checked against the code it showed. A
/// code that changed while the dialog was open is refused.
fn listed_device<'a>(view: &'a E2eeView, params: &Value, check_code: bool) -> Result<&'a CryptoPeerStatus, ApiError> {
    let user_id = param(params, "user_id")?;
    let device_id = param(params, "device_id")?;
    let peer = view
        .status
        .peers
        .iter()
        .find(|peer| peer.user_id == user_id && peer.device_id == device_id)
        .ok_or_else(|| ApiError::not_available("This device is no longer listed. Refresh devices and try again."))?;
    if check_code && param(params, "fingerprint")? != peer.fingerprint {
        return Err(ApiError::new(
            ErrorCode::Failed,
            "This security code changed while you were comparing. Compare the new numbers again.",
        ));
    }
    Ok(peer)
}

fn origin_or(origin: Option<CommandOrigin>, message: &str) -> Result<CommandOrigin, ApiError> {
    origin.ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, message))
}

/// The command an `e2ee.*` action sends, the same one the egui page sends.
/// `url` is the selected server address (needed by reset and revoke).
pub(crate) fn command(
    view: &E2eeView,
    origin: Option<CommandOrigin>,
    url: &str,
    method: &str,
    params: &Value,
) -> Result<Command, ApiError> {
    match method {
        "e2ee.retry" => Ok(Command::CryptoRefresh),
        "e2ee.verify.confirm" => {
            let peer = listed_device(view, params, true)?;
            // "Advanced · paste a code or card": the pasted text must match.
            if let Some(pasted) = params.get("pasted").and_then(Value::as_str) {
                if !approval_matches(peer, view.community, pasted) {
                    return Err(ApiError::field(
                        "pasted",
                        "No match yet. Ask them to copy their full code or card and check that this is the right device.",
                    ));
                }
            }
            Ok(Command::CryptoVerify {
                origin: origin_or(origin, "Connect to a community before verifying its devices.")?,
                user_id: peer.user_id.clone(),
                device_id: peer.device_id.clone(),
                fingerprint: peer.fingerprint.clone(),
            })
        }
        "e2ee.verify.remove" => {
            let peer = listed_device(view, params, false)?;
            Ok(Command::CryptoUnverify {
                origin: origin_or(origin, "Connect to a community before changing device verification.")?,
                user_id: peer.user_id.clone(),
                device_id: peer.device_id.clone(),
            })
        }
        "e2ee.trust.accept" => {
            let peer = listed_device(view, params, true)?;
            Ok(Command::CryptoAcceptKey {
                origin: origin_or(origin, "Connect to a community before accepting a security code.")?,
                user_id: peer.user_id.clone(),
                device_id: peer.device_id.clone(),
                fingerprint: peer.fingerprint.clone(),
            })
        }
        "e2ee.notice.dismiss" => Ok(Command::CryptoDismissNotice {
            origin: origin_or(origin, "Connect to a community first.")?,
            device_id: param(params, "device_id")?.to_owned(),
        }),
        "e2ee.devices.revoke" => {
            let device_id = param(params, "device_id")?;
            let listed = view.status.own_devices.iter().any(|device| {
                device.user_id == view.account && device.device_id == device_id
            });
            if !listed || device_id == view.status.own_device_id {
                return Err(ApiError::not_available("This device is no longer listed. Refresh devices and try again."));
            }
            if params.get("typed").and_then(Value::as_str) != Some(device_id) {
                return Err(ApiError::field("typed", format!("Type this exact device ID to confirm: {device_id}")));
            }
            Ok(Command::CryptoRevokeOwnDevice {
                device_id: device_id.to_owned(),
                url: url.to_owned(),
                user_id: view.account.to_owned(),
            })
        }
        "e2ee.device.reset" => {
            if params.get("typed").and_then(Value::as_str) != Some("RESET DEVICE") {
                return Err(ApiError::field("typed", "Type RESET DEVICE to confirm."));
            }
            if params.get("device_id").and_then(Value::as_str) != Some(view.status.own_device_id.as_str()) {
                return Err(ApiError::not_available("This device changed while the dialog was open. Check again."));
            }
            Ok(Command::CryptoResetDevice {
                confirmation: "RESET DEVICE".into(),
                url: url.to_owned(),
                user_id: view.account.to_owned(),
                expected_device_id: view.status.own_device_id.clone(),
            })
        }
        other => Err(ApiError::new(ErrorCode::UnknownMethod, format!("`{other}` is not an encryption action"))),
    }
}

/// `protection.get`: the community's message protection (R9) and this
/// person's own standing, with the egui page's wording.
pub(crate) fn protection(
    protection: &relay_protocol::CommunityProtection,
    accepted: Option<u64>,
    owner: bool,
    address: &str,
) -> Value {
    use crate::protection::{standing, Standing};
    use relay_protocol::ProtectionLevel;
    let open = protection.level == ProtectionLevel::Open;
    let standing = standing(protection, accepted);
    json!({
        "level": if open { "open" } else { "protected" },
        "revision": protection.revision,
        "standing": match standing {
            Standing::Protected => "protected",
            Standing::NeedsDecision => "needs_decision",
            Standing::Accepted => "accepted",
        },
        "owner": owner,
        "title": if open { "Not end-to-end encrypted" } else { "End-to-end encrypted" },
        "description": if open {
            format!("The server manages protection for messages, files and calls in this mode and can read them. Calls do not need device approval. {} Earlier encrypted history stays protected.", crate::app::protection_ui::connection_note(address))
        } else {
            "Messages are encrypted on each device. The server host cannot read them.".to_owned()
        },
    })
}

/// `e2ee.open_mode.accept` and `protection.set` carry the revision the page
/// showed; a newer announcement in between is refused, so nobody agrees to a
/// change they did not see.
pub(crate) fn same_revision(params: &Value, current: u64) -> Result<(), ApiError> {
    match params.get("revision").and_then(Value::as_u64) {
        Some(revision) if revision == current => Ok(()),
        Some(_) => Err(ApiError::new(ErrorCode::Failed, "The owner changed this setting while you were reading it. Check it again.")),
        None => Err(ApiError::field("revision", "`revision` is missing")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(user: &str, name: &str, device: &str, code: char) -> CryptoPeerStatus {
        CryptoPeerStatus {
            user_id: user.into(),
            name: name.into(),
            device_id: device.into(),
            fingerprint: code.to_string().repeat(64),
            verified: false,
            trusted: true,
            changed: false,
            needs_review: false,
        }
    }

    fn sample() -> CryptoUiStatus {
        let mut anna_new = peer("u-anna", "Anna", "d-anna-2", 'c');
        anna_new.needs_review = true;
        anna_new.changed = true;
        let mut bo = peer("u-bo", "bo", "d-bo", 'd');
        bo.verified = true;
        CryptoUiStatus {
            own_device_id: "d-me".into(),
            own_fingerprint: "a".repeat(64),
            peers: vec![bo, peer("u-anna", "Anna", "d-anna-1", 'b'), anna_new],
            own_devices: vec![peer("u-me", "Me", "d-me", 'a'), peer("u-me", "Me", "d-me-old", 'e')],
            supported: true,
            ..Default::default()
        }
    }

    fn view(status: &CryptoUiStatus) -> E2eeView<'_> {
        E2eeView { status, connected: true, open_mode: false, compatible_server: true, account: "u-me", community: "srv" }
    }

    fn err(result: Result<Command, ApiError>) -> ApiError {
        match result {
            Err(error) => error,
            Ok(_) => panic!("expected the action to be refused"),
        }
    }

    fn origin() -> Option<CommandOrigin> {
        Some(CommandOrigin { url: "relay://x".into(), server_id: "srv".into(), user_id: "u-me".into() })
    }

    #[test]
    fn summary_and_people_match_the_egui_page() {
        let status = sample();
        let value = super::status(&view(&status));
        assert_eq!(value["summary"]["kind"], "needs_review");
        assert_eq!(value["summary"]["title"], "A security code changed");
        assert_eq!(value["own"]["security_code"], "a".repeat(64));
        assert!(value["own"]["card"].as_str().unwrap().contains("\"relay_device_check\": 1"));
        let people = super::people(&view(&status));
        let list = people["people"].as_array().unwrap();
        // Sorted case-insensitively: Anna before bo.
        assert_eq!(list[0]["name"], "Anna");
        assert_eq!(list[0]["action"], "Review");
        assert_eq!(list[0]["devices"][1]["label"], "Security code changed · nothing is shared with the new code yet");
        assert_eq!(list[1]["label"], "Verified");
    }

    #[test]
    fn not_connected_says_so_without_details() {
        let status = sample();
        let mut v = view(&status);
        v.connected = false;
        let value = super::status(&v);
        assert_eq!(value["connected"], false);
        assert!(value.get("own").is_none());
    }

    #[test]
    fn verify_get_gives_safety_number_rows_per_device() {
        let status = sample();
        let value = verify_get(&view(&status), &json!({"user_id": "u-anna"})).unwrap();
        let devices = value["devices"].as_array().unwrap();
        assert_eq!(devices.len(), 2);
        let row = devices[0]["rows"][0].as_str().unwrap();
        assert_eq!(row.split("  ").count(), 4);
        let one = verify_get(&view(&status), &json!({"user_id": "u-anna", "device_id": "d-anna-2"})).unwrap();
        assert_eq!(one["devices"].as_array().unwrap().len(), 1);
        assert!(verify_get(&view(&status), &json!({"user_id": "nobody"})).is_err());
    }

    #[test]
    fn verify_refuses_a_code_that_changed_meanwhile() {
        let status = sample();
        let stale = json!({"user_id": "u-anna", "device_id": "d-anna-1", "fingerprint": "f".repeat(64)});
        let refused = err(command(&view(&status), origin(), "relay://x", "e2ee.verify.confirm", &stale));
        assert_eq!(refused.code, ErrorCode::Failed);
        let fresh = json!({"user_id": "u-anna", "device_id": "d-anna-1", "fingerprint": "b".repeat(64)});
        assert!(matches!(
            command(&view(&status), origin(), "relay://x", "e2ee.verify.confirm", &fresh),
            Ok(Command::CryptoVerify { .. })
        ));
        assert_eq!(
            err(command(&view(&status), None, "relay://x", "e2ee.verify.confirm", &fresh)).code,
            ErrorCode::NotSignedIn
        );
    }

    #[test]
    fn pasted_code_must_match_the_device() {
        let status = sample();
        let mut params = json!({"user_id": "u-anna", "device_id": "d-anna-1", "fingerprint": "b".repeat(64), "pasted": "c".repeat(64)});
        let refused = err(command(&view(&status), origin(), "", "e2ee.verify.confirm", &params));
        assert_eq!(refused.field.as_deref(), Some("pasted"));
        params["pasted"] = json!("b".repeat(64));
        assert!(command(&view(&status), origin(), "", "e2ee.verify.confirm", &params).is_ok());
    }

    #[test]
    fn protection_reports_the_standing_and_refuses_a_stale_revision() {
        use relay_protocol::{CommunityProtection, ProtectionLevel};
        let open = CommunityProtection { level: ProtectionLevel::Open, revision: 4, ..Default::default() };
        let value = protection(&open, Some(3), false, "http://127.0.0.1:4595");
        assert_eq!(value["standing"], "needs_decision");
        assert!(value["description"].as_str().unwrap().contains("does not encrypt"));
        assert_eq!(protection(&open, Some(4), false, "")["standing"], "accepted");
        assert!(same_revision(&json!({"revision": 4}), 4).is_ok());
        assert_eq!(same_revision(&json!({"revision": 3}), 4).unwrap_err().code, ErrorCode::Failed);
    }

    #[test]
    fn reset_and_revoke_need_the_typed_confirmation() {
        let status = sample();
        let v = view(&status);
        let reset = json!({"device_id": "d-me", "typed": "reset device"});
        assert_eq!(err(command(&v, origin(), "u", "e2ee.device.reset", &reset)).field.as_deref(), Some("typed"));
        let reset = json!({"device_id": "d-me", "typed": "RESET DEVICE"});
        assert!(matches!(command(&v, origin(), "u", "e2ee.device.reset", &reset), Ok(Command::CryptoResetDevice { .. })));
        // The current device cannot be revoked, another one only with its exact id typed.
        let own = json!({"device_id": "d-me", "typed": "d-me"});
        assert!(command(&v, origin(), "u", "e2ee.devices.revoke", &own).is_err());
        let other = json!({"device_id": "d-me-old", "typed": "d-me"});
        assert!(command(&v, origin(), "u", "e2ee.devices.revoke", &other).is_err());
        let other = json!({"device_id": "d-me-old", "typed": "d-me-old"});
        assert!(matches!(command(&v, origin(), "u", "e2ee.devices.revoke", &other), Ok(Command::CryptoRevokeOwnDevice { .. })));
    }
}
