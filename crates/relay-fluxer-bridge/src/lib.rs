//! Pure translation between Relay and the Fluxer client's protocol.
//!
//! Everything here is plain data in, plain data out: no window, no socket,
//! no keys, no dependency on `relay-client`. That keeps the tests runnable
//! on Linux. The wiring that owns `network::Network` lives in
//! `crates/relay-client/src/fluxer_bridge/` and calls into this crate.
//!
//! One module per area. Shared pieces are `ids` and the types below.
//! See `docs/fluxer-bridge/extension-points.md`.

pub mod discovery;
pub mod engine;
pub mod gateway;
pub mod guild_admin;
pub mod ids;
pub mod inflate;
pub mod lazy;
pub mod messaging;
pub mod people;
pub mod relay_host;
pub mod rest;
pub mod voice;
pub mod world;

use serde_json::Value;

/// One REST call from the client, already stripped of the `/api/v1` prefix.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// Upper case: `GET`, `POST`, `PATCH`, `PUT`, `DELETE`.
    pub method: String,
    /// Starts with `/`, no query string, for example `/channels/123/messages`.
    pub path: String,
    /// Decoded query pairs in the order sent.
    pub query: Vec<(String, String)>,
    /// `Value::Null` when the call has no JSON body.
    pub body: Value,
    /// The body as sent, for uploads that are not JSON. Empty otherwise.
    pub raw: Vec<u8>,
}

impl Request {
    /// Path segments without the leading slash: `/guilds/1/roles` gives
    /// `["guilds", "1", "roles"]`.
    pub fn segments(&self) -> Vec<&str> {
        self.path
            .split('/')
            .filter(|part| !part.is_empty())
            .collect()
    }

    pub fn query_value(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// The answer to a REST call.
#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    pub status: u16,
    /// `Value::Null` sends an empty body (use with 204).
    pub body: Value,
}

impl Response {
    pub fn ok(body: Value) -> Self {
        Self { status: 200, body }
    }

    pub fn no_content() -> Self {
        Self {
            status: 204,
            body: Value::Null,
        }
    }

    /// Fluxer's error shape: `{"code": "...", "message": "..."}`.
    pub fn error(status: u16, code: &str, message: &str) -> Self {
        Self {
            status,
            body: serde_json::json!({ "code": code, "message": message }),
        }
    }

    /// For a route Relay does not have. The client degrades on a 404.
    pub fn unsupported(what: &str) -> Self {
        Self::error(
            404,
            "UNKNOWN_ROUTE",
            &format!("Relay does not support {what}"),
        )
    }
}

/// One gateway DISPATCH event (`op` 0). The session adds `s` and the envelope.
#[derive(Clone, Debug, PartialEq)]
pub struct Dispatch {
    /// Upper case event name, for example `MESSAGE_CREATE`.
    pub event: &'static str,
    pub data: Value,
}

/// Id lookup the area modules use, so they do not depend on where the map
/// is stored. `ids::IdMap` implements it.
pub trait Ids {
    /// The snowflake for a Relay id, as the decimal string the client expects.
    /// `created_ms` is used only the first time an id is seen.
    fn snowflake(&mut self, kind: ids::Kind, relay_id: &str, created_ms: u64) -> String;
    /// The Relay id behind a snowflake the client sent, if it is of `kind`.
    fn relay_id(&self, kind: ids::Kind, snowflake: &str) -> Option<String>;
    /// The snowflake of a Relay id that has been seen before, without
    /// creating one. Use it for references to objects that may not be loaded.
    fn existing(&self, kind: ids::Kind, relay_id: &str) -> Option<String>;
}

impl Ids for ids::IdMap {
    fn snowflake(&mut self, kind: ids::Kind, relay_id: &str, created_ms: u64) -> String {
        ids::IdMap::snowflake(self, kind, relay_id, created_ms).to_string()
    }

    fn relay_id(&self, kind: ids::Kind, snowflake: &str) -> Option<String> {
        let number = snowflake.parse::<u64>().ok()?;
        match ids::IdMap::relay_id(self, number) {
            Some((found, id)) if found == kind => Some(id.to_owned()),
            _ => None,
        }
    }

    fn existing(&self, kind: ids::Kind, relay_id: &str) -> Option<String> {
        ids::IdMap::existing(self, kind, relay_id).map(|value| value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_splits_its_path_and_finds_query_values() {
        let request = Request {
            method: "GET".into(),
            path: "/channels/42/messages".into(),
            query: vec![("limit".into(), "50".into())],
            body: Value::Null,
            raw: Vec::new(),
        };
        assert_eq!(request.segments(), ["channels", "42", "messages"]);
        assert_eq!(request.query_value("limit"), Some("50"));
        assert_eq!(request.query_value("before"), None);
    }

    #[test]
    fn ids_trait_gives_decimal_strings_and_checks_the_kind() {
        let dir = tempfile::tempdir().unwrap();
        let mut map = ids::IdMap::open(dir.path()).unwrap();
        let flake = Ids::snowflake(&mut map, ids::Kind::Channel, "general", 1_700_000_000_000);
        assert!(flake.parse::<u64>().unwrap() > 0);
        assert_eq!(
            Ids::relay_id(&map, ids::Kind::Channel, &flake).as_deref(),
            Some("general")
        );
        assert_eq!(Ids::relay_id(&map, ids::Kind::User, &flake), None);
        assert_eq!(
            Ids::existing(&map, ids::Kind::Channel, "general"),
            Some(flake.clone())
        );
        assert_eq!(Ids::existing(&map, ids::Kind::Channel, "never seen"), None);
        assert_eq!(
            Ids::relay_id(&map, ids::Kind::Channel, "not a number"),
            None
        );
    }
}
