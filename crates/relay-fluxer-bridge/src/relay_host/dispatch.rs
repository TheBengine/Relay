// SPDX-License-Identifier: AGPL-3.0-or-later
//! Routes a parsed call to its handler.
//!
//! The dispatcher is generic over the core it hands to handlers, so the
//! wiring in `relay-client` passes its real core and the tests here pass a
//! plain struct.

use super::envelope::{ApiError, ErrorCode, Invoke, Outgoing};
use super::methods;
use serde_json::Value;
use std::collections::BTreeMap;

pub type Handler<C> = fn(&mut C, &Value) -> Result<Value, ApiError>;

pub struct Dispatcher<C> {
    handlers: BTreeMap<&'static str, Handler<C>>,
}

impl<C> Default for Dispatcher<C> {
    fn default() -> Self {
        Self { handlers: BTreeMap::new() }
    }
}

impl<C> Dispatcher<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a handler. Panics for a name nobody owns or one already taken,
    /// because that is a programming error caught by the first test run.
    pub fn register(&mut self, name: &'static str, handler: Handler<C>) -> &mut Self {
        assert!(
            methods::owner(name).is_some(),
            "{name} is not in the Relay-only method catalogue or another stream's namespace"
        );
        assert!(self.handlers.insert(name, handler).is_none(), "{name} registered twice");
        self
    }

    pub fn has(&self, name: &str) -> bool {
        self.handlers.contains_key(name)
    }

    /// Answers one call. A catalogued method without a handler answers
    /// `not_available`, so the page can show the control as "coming".
    pub fn handle(&self, core: &mut C, call: &Invoke) -> Outgoing {
        let result = match self.handlers.get(call.method.as_str()) {
            Some(handler) => handler(core, &call.params),
            None if methods::owner(&call.method).is_some() => Err(ApiError::not_available(
                "This is not available in this version of Relay yet.",
            )),
            None => Err(ApiError::new(ErrorCode::UnknownMethod, "Unknown method.")),
        };
        Outgoing::Result { id: call.id, result }
    }

    /// Parses and answers one raw IPC message. `None` when the message had
    /// no usable id, so there is nobody to answer.
    pub fn handle_text(&self, core: &mut C, text: &str) -> Option<Outgoing> {
        match Invoke::parse(text) {
            Ok(call) => Some(self.handle(core, &call)),
            Err((Some(id), error)) => Some(Outgoing::Result { id, result: Err(error) }),
            Err((None, _)) => None,
        }
    }

    /// Catalogued Relay-only methods that have no handler yet. The PR lists
    /// these so nothing is mistaken for finished.
    pub fn missing(&self) -> Vec<&'static str> {
        methods::METHODS
            .iter()
            .map(|method| method.name)
            .filter(|name| !self.handlers.contains_key(name))
            .collect()
    }
}

/// Reads a required string parameter.
pub fn param_str<'a>(params: &'a Value, name: &str) -> Result<&'a str, ApiError> {
    params
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::field(name, format!("{name} is required.")))
}

/// Reads a required boolean parameter.
pub fn param_bool(params: &Value, name: &str) -> Result<bool, ApiError> {
    params
        .get(name)
        .and_then(Value::as_bool)
        .ok_or_else(|| ApiError::field(name, format!("{name} must be true or false.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Default)]
    struct Core {
        calls: u32,
    }

    fn status(core: &mut Core, _: &Value) -> Result<Value, ApiError> {
        core.calls += 1;
        Ok(json!({"ready": true}))
    }

    fn verify(_: &mut Core, params: &Value) -> Result<Value, ApiError> {
        Ok(json!({"user": param_str(params, "user")?}))
    }

    fn dispatcher() -> Dispatcher<Core> {
        let mut d = Dispatcher::new();
        d.register("e2ee.status", status).register("e2ee.verify.get", verify);
        d
    }

    fn call(method: &str, params: Value) -> Invoke {
        Invoke { id: 9, method: method.into(), params }
    }

    #[test]
    fn routes_to_the_handler_with_the_core() {
        let mut core = Core::default();
        let out = dispatcher().handle(&mut core, &call("e2ee.status", json!({})));
        assert_eq!(out, Outgoing::Result { id: 9, result: Ok(json!({"ready": true})) });
        assert_eq!(core.calls, 1);
    }

    #[test]
    fn handler_errors_reach_the_page() {
        let out = dispatcher().handle(&mut Core::default(), &call("e2ee.verify.get", json!({})));
        let Outgoing::Result { result: Err(error), .. } = out else { panic!() };
        assert_eq!(error.field.as_deref(), Some("user"));
    }

    #[test]
    fn catalogued_but_unbuilt_is_not_available_and_unknown_is_unknown() {
        let d = dispatcher();
        let mut core = Core::default();
        let Outgoing::Result { result: Err(e), .. } = d.handle(&mut core, &call("hosting.status", json!({})))
        else {
            panic!()
        };
        assert_eq!(e.code, ErrorCode::NotAvailable);
        let Outgoing::Result { result: Err(e), .. } = d.handle(&mut core, &call("hosting.nope", json!({})))
        else {
            panic!()
        };
        assert_eq!(e.code, ErrorCode::UnknownMethod);
        assert!(d.missing().contains(&"hosting.status"));
        assert!(!d.missing().contains(&"e2ee.status"));
    }

    #[test]
    fn raw_text_with_an_id_always_gets_an_answer() {
        let d = dispatcher();
        let mut core = Core::default();
        assert!(d.handle_text(&mut core, "not json").is_none());
        let out = d
            .handle_text(&mut core, r#"{"op":"relay.invoke","id":3,"method":"BAD"}"#)
            .unwrap();
        assert!(matches!(out, Outgoing::Result { id: 3, result: Err(_) }));
        let out = d
            .handle_text(&mut core, r#"{"op":"relay.invoke","id":4,"method":"e2ee.status"}"#)
            .unwrap();
        assert!(matches!(out, Outgoing::Result { id: 4, result: Ok(_) }));
    }

    #[test]
    #[should_panic(expected = "not in the Relay-only method catalogue")]
    fn registering_an_uncatalogued_name_is_a_bug() {
        Dispatcher::<Core>::new().register("made.up", status);
    }

    #[test]
    fn other_streams_can_register_in_their_namespace() {
        let mut d = Dispatcher::<Core>::new();
        d.register("call.join", status);
        assert!(d.has("call.join"));
    }
}
