// SPDX-License-Identifier: AGPL-3.0-or-later
//! What crosses the window boundary, in both directions.

use serde::Serialize;
use serde_json::{json, Value};

/// The IPC operation name the page uses for this channel. The foundation's
/// window code hands every IPC message with this `op` to the dispatcher.
pub const OP: &str = "relay.invoke";

/// Upper bound for one incoming message. Settings patches are a few hundred
/// bytes; the largest legitimate input (a history backup passphrase plus a
/// path) is far below this.
pub const MAX_INVOKE_BYTES: usize = 256 * 1024;

/// One call from the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Invoke {
    pub id: u32,
    pub method: String,
    pub params: Value,
}

impl Invoke {
    /// Parses one IPC message. Anything that is not a well-formed
    /// `relay.invoke` gives an error the caller can send back when the id is
    /// known, or drop when it is not.
    pub fn parse(text: &str) -> Result<Self, (Option<u32>, ApiError)> {
        if text.len() > MAX_INVOKE_BYTES {
            return Err((None, ApiError::bad_request("The request is too large.")));
        }
        let value: Value = serde_json::from_str(text)
            .map_err(|_| (None, ApiError::bad_request("The request is not valid JSON.")))?;
        let object = value
            .as_object()
            .ok_or((None, ApiError::bad_request("The request must be a JSON object.")))?;
        let id = object
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|id| u32::try_from(id).ok());
        if object.get("op").and_then(Value::as_str) != Some(OP) {
            return Err((id, ApiError::bad_request("Unknown operation.")));
        }
        let id = id.ok_or((None, ApiError::bad_request("The request has no id.")))?;
        let method = object
            .get("method")
            .and_then(Value::as_str)
            .filter(|m| valid_method_name(m))
            .ok_or((Some(id), ApiError::bad_request("The method name is not valid.")))?
            .to_owned();
        let params = match object.get("params") {
            None | Some(Value::Null) => Value::Object(Default::default()),
            Some(Value::Object(map)) => Value::Object(map.clone()),
            Some(_) => {
                return Err((Some(id), ApiError::bad_request("Parameters must be an object.")))
            }
        };
        Ok(Self { id, method, params })
    }
}

/// `area.action` or `area.sub.action`: lower-case ASCII words joined by dots.
pub fn valid_method_name(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    name.len() <= 64
        && parts.len() >= 2
        && parts.iter().all(|part| {
            let mut chars = part.chars();
            matches!(chars.next(), Some('a'..='z'))
                && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
        })
}

/// Why a call failed. The page shows `message` and may react to `code`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The call itself was malformed or a value was out of range.
    BadRequest,
    /// No such method in the catalogue.
    UnknownMethod,
    /// In the catalogue, but this build or this community cannot do it yet.
    NotAvailable,
    /// The server wants "confirm it's you" first (`/api/account/confirm`).
    ConfirmationRequired,
    /// Not signed in to the community the call is about.
    NotSignedIn,
    /// Another operation of the same kind is running; try again later.
    Busy,
    /// It was tried and did not work; `message` says why.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    /// The settings field a `bad_request` is about, as a dotted path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), field: None }
    }
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::BadRequest, message)
    }
    pub fn field(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self { field: Some(field.into()), ..Self::bad_request(message) }
    }
    pub fn not_available(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotAvailable, message)
    }
    pub fn failed(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Failed, message)
    }
}

/// One message to the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Outgoing {
    Result { id: u32, result: Result<Value, ApiError> },
    Event { topic: String, value: Value },
}

impl Outgoing {
    pub fn event(topic: impl Into<String>, value: Value) -> Self {
        Self::Event { topic: topic.into(), value }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Self::Result { id, result: Ok(value) } => {
                json!({"kind": "result", "id": id, "ok": true, "value": value})
            }
            Self::Result { id, result: Err(error) } => {
                json!({"kind": "result", "id": id, "ok": false, "error": error})
            }
            Self::Event { topic, value } => json!({"kind": "event", "topic": topic, "value": value}),
        }
    }

    /// The script the window evaluates to deliver this message. The JSON is
    /// embedded as a literal, so it is escaped for a script context: no
    /// `</script>`, no line separators that end a JavaScript string.
    pub fn to_script(&self) -> String {
        format!(
            "window.__relayHost&&window.__relayHost.deliver({})",
            script_safe_json(&self.to_json())
        )
    }
}

fn script_safe_json(value: &Value) -> String {
    let text = value.to_string();
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_well_formed_call() {
        let call = Invoke::parse(
            r#"{"op":"relay.invoke","id":7,"method":"audio.settings.get","params":{"a":1}}"#,
        )
        .unwrap();
        assert_eq!(call.id, 7);
        assert_eq!(call.method, "audio.settings.get");
        assert_eq!(call.params, json!({"a": 1}));
    }

    #[test]
    fn missing_params_become_an_empty_object() {
        let call = Invoke::parse(r#"{"op":"relay.invoke","id":1,"method":"e2ee.status"}"#).unwrap();
        assert_eq!(call.params, json!({}));
    }

    #[test]
    fn rejects_other_ops_bad_ids_and_bad_names() {
        assert_eq!(
            Invoke::parse(r#"{"op":"gateway.send","id":3}"#).unwrap_err().0,
            Some(3)
        );
        assert_eq!(Invoke::parse(r#"{"op":"relay.invoke","method":"a.b"}"#).unwrap_err().0, None);
        assert_eq!(
            Invoke::parse(r#"{"op":"relay.invoke","id":-1,"method":"a.b"}"#).unwrap_err().0,
            None
        );
        for bad in ["audio", "Audio.get", "audio..get", "audio.get()", "../x.y", "a.b-c"] {
            let text = json!({"op": "relay.invoke", "id": 2, "method": bad}).to_string();
            let (id, error) = Invoke::parse(&text).unwrap_err();
            assert_eq!(id, Some(2), "{bad}");
            assert_eq!(error.code, ErrorCode::BadRequest);
        }
        let text = r#"{"op":"relay.invoke","id":2,"method":"a.b","params":[1]}"#;
        assert_eq!(Invoke::parse(text).unwrap_err().0, Some(2));
    }

    #[test]
    fn rejects_oversized_input() {
        let huge = format!(
            r#"{{"op":"relay.invoke","id":1,"method":"a.b","params":{{"x":"{}"}}}}"#,
            "a".repeat(MAX_INVOKE_BYTES)
        );
        assert_eq!(Invoke::parse(&huge).unwrap_err().1.code, ErrorCode::BadRequest);
    }

    #[test]
    fn results_and_events_have_the_documented_shape() {
        let ok = Outgoing::Result { id: 4, result: Ok(json!({"x": 1})) };
        assert_eq!(ok.to_json(), json!({"kind":"result","id":4,"ok":true,"value":{"x":1}}));
        let err = Outgoing::Result { id: 5, result: Err(ApiError::field("bitrate_kbps", "Too high.")) };
        assert_eq!(
            err.to_json(),
            json!({"kind":"result","id":5,"ok":false,"error":{"code":"bad_request","message":"Too high.","field":"bitrate_kbps"}})
        );
        let event = Outgoing::event("audio", json!({"level": 0.5}));
        assert_eq!(event.to_json(), json!({"kind":"event","topic":"audio","value":{"level":0.5}}));
    }

    #[test]
    fn script_cannot_break_out_of_its_literal() {
        let event = Outgoing::event("help", json!({"text": "</script><b>&\u{2028}"}));
        let script = event.to_script();
        assert!(!script.contains("</script>"));
        assert!(!script.contains('\u{2028}'));
        assert!(script.starts_with("window.__relayHost&&window.__relayHost.deliver({"));
        // The escaped text still decodes to the original.
        let inner = &script["window.__relayHost&&window.__relayHost.deliver(".len()..script.len() - 1];
        assert_eq!(serde_json::from_str::<Value>(inner).unwrap(), event.to_json());
    }
}
