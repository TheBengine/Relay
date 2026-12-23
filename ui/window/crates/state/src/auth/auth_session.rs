// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/state/AuthSession.ts and models/AuthSession.ts

use base::wire::When;
use base::Str;
use rx::Obs;
use serde::Deserialize;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FetchStatus {
    #[default]
    Idle,
    Pending,
    Success,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Location {
    city: Option<Str>,
    region: Option<Str>,
    country: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct ClientInfo {
    os: Option<Str>,
    platform: Option<Str>,
    browser: Option<Str>,
    device: Option<Str>,
    location: Option<Location>,
}

/// A device that is signed in to this account.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AuthSession {
    #[serde(rename = "id_hash")]
    pub id: Str,
    pub approx_last_used_at: Option<When>,
    client_info: Option<ClientInfo>,
    pub masked_ip: Option<Str>,
    #[serde(rename = "current")]
    pub is_current: bool,
}

impl AuthSession {
    pub fn client_os(&self) -> Option<Str> {
        self.client_info.as_ref()?.os.clone()
    }
    pub fn client_platform(&self) -> Option<Str> {
        self.client_info.as_ref()?.platform.clone()
    }
    pub fn client_browser(&self) -> Option<Str> {
        self.client_info.as_ref()?.browser.clone()
    }
    pub fn is_mobile(&self) -> bool {
        self.client_info.as_ref().and_then(|info| info.device.as_deref()) == Some("mobile")
    }
    pub fn client_location(&self) -> Option<Str> {
        let Location { city, region, country } = self.client_info.as_ref()?.location.as_ref()?;
        let parts: Vec<&str> = [city, region, country].into_iter().flatten().map(Str::as_str).filter(|part| !part.is_empty()).collect();
        (!parts.is_empty()).then(|| parts.join(", ").into())
    }
}

#[derive(Default)]
pub struct AuthSessionsStore {
    auth_sessions: Obs<Vec<Rc<AuthSession>>>,
    fetch_status: Obs<FetchStatus>,
}

rx::store!(pub fn auth_sessions() -> AuthSessionsStore = AuthSessionsStore::default(););

impl AuthSessionsStore {
    pub fn auth_sessions(&self) -> Vec<Rc<AuthSession>> {
        self.auth_sessions.get()
    }
    pub fn fetch_status(&self) -> FetchStatus {
        self.fetch_status.get()
    }
    pub fn fetch_pending(&self) {
        self.fetch_status.set(FetchStatus::Pending);
    }
    pub fn fetch_success(&self, sessions: Vec<AuthSession>) {
        rx::batch(|| {
            self.auth_sessions.set(sessions.into_iter().map(Rc::new).collect());
            self.fetch_status.set(FetchStatus::Success);
        });
    }
    pub fn fetch_error(&self) {
        self.fetch_status.set(FetchStatus::Error);
    }
    pub fn logout_success(&self, session_id_hashes: &[Str]) {
        self.auth_sessions.update(|sessions| sessions.retain(|session| !session_id_hashes.contains(&session.id)));
    }
    pub fn reset(&self) {
        rx::batch(|| {
            self.auth_sessions.set(Vec::new());
            self.fetch_status.set(FetchStatus::Idle);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_server_sends() {
        let text = r#"{"id_hash":"a","approx_last_used_at":"2026-12-23T06:50:09Z","current":true,"masked_ip":null,
            "client_info":{"os":"Windows","platform":"Relay","device":"desktop","location":{"city":"Aarhus","region":null,"country":"Denmark"}}}"#;
        let session: AuthSession = serde_json::from_str(text).unwrap();
        assert_eq!(session.client_location().as_deref(), Some("Aarhus, Denmark"));
        assert!(session.is_current && !session.is_mobile() && session.client_browser().is_none());
        let bare: AuthSession = serde_json::from_str(r#"{"id_hash":"b","current":false}"#).unwrap();
        assert_eq!((bare.client_os(), bare.client_location()), (None, None));
    }

    #[test]
    fn signed_out_devices_leave_the_list() {
        let store = AuthSessionsStore::default();
        store.fetch_success(["a", "b", "c"].map(|id| AuthSession { id: id.into(), ..AuthSession::default() }).into());
        store.logout_success(&["a".into(), "c".into()]);
        assert_eq!(store.auth_sessions().iter().map(|session| session.id.clone()).collect::<Vec<_>>(), ["b"]);
    }
}
