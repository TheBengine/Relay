//! One gateway session with the client: HELLO, IDENTIFY, READY, heartbeat,
//! dispatch numbering and close codes. Frames are JSON text here; the wiring
//! decodes the client's zstd stream before calling `on_frame`.
//!
//! Protocol notes: `docs/fluxer-bridge/gateway-protocol.md`.

use crate::Dispatch;
use serde_json::{json, Value};

pub const OP_DISPATCH: u8 = 0;
pub const OP_HEARTBEAT: u8 = 1;
pub const OP_IDENTIFY: u8 = 2;
pub const OP_PRESENCE_UPDATE: u8 = 3;
pub const OP_VOICE_STATE_UPDATE: u8 = 4;
pub const OP_RESUME: u8 = 6;
pub const OP_REQUEST_GUILD_MEMBERS: u8 = 8;
pub const OP_INVALID_SESSION: u8 = 9;
pub const OP_HELLO: u8 = 10;
pub const OP_HEARTBEAT_ACK: u8 = 11;
pub const OP_LAZY_REQUEST: u8 = 14;
pub const OP_REQUEST_GUILD_COUNTS: u8 = 15;

/// Fluxer's own server uses this interval.
pub const HEARTBEAT_INTERVAL_MS: u64 = 41_250;

/// The client reconnects and resumes on this code. Used when Relay lost its
/// server connection.
pub const CLOSE_RECONNECT: u16 = 4000;
/// The only code on which the client signs the account out.
pub const CLOSE_SIGNED_OUT: u16 = 4004;

/// What the session wants sent or done.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// A JSON text frame for the client.
    Text(String),
    /// Close the socket with this code and reason.
    Close { code: u16, reason: String },
    /// The client sent IDENTIFY with this token. The bridge checks the token,
    /// then calls `ready` or `reject`.
    Identify {
        token: String,
        initial_guild_id: Option<String>,
    },
    /// A client opcode the session does not handle itself (presence, voice
    /// state, member requests, subscriptions). Offered to the areas.
    Op { op: u8, data: Value },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// HELLO sent, waiting for IDENTIFY or RESUME.
    Greeting,
    /// IDENTIFY received, READY not sent yet.
    Identifying,
    Ready,
    Closed,
}

pub struct Session {
    state: State,
    sequence: u64,
}

impl Session {
    /// Call when the socket opens. Send the returned frame first.
    pub fn open() -> (Session, Out) {
        let hello = json!({"op": OP_HELLO, "d": {"heartbeat_interval": HEARTBEAT_INTERVAL_MS}});
        (
            Session {
                state: State::Greeting,
                sequence: 0,
            },
            Out::Text(hello.to_string()),
        )
    }

    pub fn is_ready(&self) -> bool {
        self.state == State::Ready
    }

    /// One decoded text frame from the client.
    pub fn on_frame(&mut self, text: &str) -> Vec<Out> {
        if self.state == State::Closed {
            return Vec::new();
        }
        let Ok(mut frame) = serde_json::from_str::<Value>(text) else {
            return vec![self.close(CLOSE_RECONNECT, "frame is not JSON")];
        };
        let Some(op) = frame
            .get("op")
            .and_then(Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
        else {
            return vec![self.close(CLOSE_RECONNECT, "invalid or missing op")];
        };
        let data = frame.get_mut("d").map(Value::take).unwrap_or_default();
        match op {
            OP_HEARTBEAT => vec![Out::Text(json!({"op": OP_HEARTBEAT_ACK}).to_string())],
            OP_IDENTIFY => {
                let Some(token) = data.get("token").and_then(Value::as_str) else {
                    return vec![self.close(CLOSE_SIGNED_OUT, "identify without token")];
                };
                self.state = State::Identifying;
                self.sequence = 0;
                vec![Out::Identify {
                    token: token.to_owned(),
                    initial_guild_id: data
                        .get("initial_guild_id")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                }]
            }
            // Sessions are never resumed: the client then identifies again on
            // the same socket and reloads history over REST.
            OP_RESUME => vec![Out::Text(
                json!({"op": OP_INVALID_SESSION, "d": false}).to_string(),
            )],
            other if self.state == State::Ready => vec![Out::Op { op: other, data }],
            // Before READY nothing else is meaningful. Ignore it; closing
            // would only make the client reconnect.
            _ => Vec::new(),
        }
    }

    /// The token was accepted: send READY. `ready` is the `d` object.
    pub fn ready(&mut self, ready: Value) -> Vec<Out> {
        if self.state != State::Identifying {
            return Vec::new();
        }
        self.state = State::Ready;
        vec![self.frame("READY", &ready)]
    }

    /// The token was not accepted: the client signs the account out.
    pub fn reject(&mut self) -> Vec<Out> {
        vec![self.close(CLOSE_SIGNED_OUT, "token not accepted")]
    }

    /// An event for the client. Dropped until READY has been sent, because
    /// READY carries the full state.
    pub fn dispatch(&mut self, dispatch: &Dispatch) -> Vec<Out> {
        if self.state != State::Ready {
            return Vec::new();
        }
        vec![self.frame(dispatch.event, &dispatch.data)]
    }

    /// Relay lost its server connection: the client shows "reconnecting".
    pub fn server_lost(&mut self) -> Vec<Out> {
        if self.state == State::Closed {
            return Vec::new();
        }
        vec![self.close(CLOSE_RECONNECT, "Relay lost the server connection")]
    }

    fn frame(&mut self, event: &str, data: &Value) -> Out {
        self.sequence += 1;
        // Serialize the borrowed payload directly, including for large READY frames.
        #[derive(serde::Serialize)]
        struct Frame<'a> {
            op: u8,
            t: &'a str,
            s: u64,
            d: &'a Value,
        }
        let frame = Frame {
            op: OP_DISPATCH,
            t: event,
            s: self.sequence,
            d: data,
        };
        Out::Text(serde_json::to_string(&frame).expect("gateway frame contains only JSON values"))
    }

    fn close(&mut self, code: u16, reason: &str) -> Out {
        self.state = State::Closed;
        Out::Close {
            code,
            reason: reason.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(out: &Out) -> Value {
        match out {
            Out::Text(text) => serde_json::from_str(text).unwrap(),
            other => panic!("expected a text frame, got {other:?}"),
        }
    }

    fn identified() -> Session {
        let (mut session, _) = Session::open();
        session.on_frame(r#"{"op":2,"d":{"token":"t","flags":30}}"#);
        session
    }

    #[test]
    fn hello_then_identify_then_ready() {
        let (mut session, hello) = Session::open();
        assert_eq!(
            text(&hello),
            json!({"op": 10, "d": {"heartbeat_interval": 41250}})
        );
        let out = session.on_frame(
            r#"{"op":2,"d":{"token":"abc","flags":30,"initial_guild_id":"7","properties":{}}}"#,
        );
        assert_eq!(
            out,
            vec![Out::Identify {
                token: "abc".into(),
                initial_guild_id: Some("7".into())
            }]
        );
        assert!(!session.is_ready());
        let ready = session.ready(json!({"session_id": "s", "guilds": []}));
        let frame = text(&ready[0]);
        assert_eq!(frame["op"], 0);
        assert_eq!(frame["t"], "READY");
        assert_eq!(frame["s"], 1);
        assert_eq!(frame["d"]["session_id"], "s");
        assert!(session.is_ready());
    }

    #[test]
    fn heartbeat_is_acknowledged_in_every_state() {
        let (mut session, _) = Session::open();
        assert_eq!(
            text(&session.on_frame(r#"{"op":1,"d":0}"#)[0]),
            json!({"op": 11})
        );
        let mut session = identified();
        session.ready(json!({}));
        assert_eq!(
            text(&session.on_frame(r#"{"op":1,"d":5}"#)[0]),
            json!({"op": 11})
        );
    }

    #[test]
    fn dispatches_count_up_after_ready_and_are_dropped_before() {
        let (mut session, _) = Session::open();
        let event = Dispatch {
            event: "MESSAGE_CREATE",
            data: json!({"id": "1"}),
        };
        assert!(session.dispatch(&event).is_empty());
        session.on_frame(r#"{"op":2,"d":{"token":"t"}}"#);
        assert!(session.dispatch(&event).is_empty());
        session.ready(json!({}));
        assert_eq!(text(&session.dispatch(&event)[0])["s"], 2);
        assert_eq!(text(&session.dispatch(&event)[0])["s"], 3);
    }

    #[test]
    fn resume_is_refused_so_the_client_identifies_again() {
        let (mut session, _) = Session::open();
        let out = session.on_frame(r#"{"op":6,"d":{"token":"t","session_id":"old","seq":9}}"#);
        assert_eq!(text(&out[0]), json!({"op": 9, "d": false}));
        let out = session.on_frame(r#"{"op":2,"d":{"token":"t"}}"#);
        assert!(matches!(out[0], Out::Identify { .. }));
    }

    #[test]
    fn server_drop_closes_with_a_resumable_code() {
        let mut session = identified();
        session.ready(json!({}));
        assert_eq!(
            session.server_lost(),
            vec![Out::Close {
                code: 4000,
                reason: "Relay lost the server connection".into()
            }]
        );
        assert!(session.server_lost().is_empty());
        assert!(session.on_frame(r#"{"op":1,"d":0}"#).is_empty());
    }

    #[test]
    fn a_rejected_token_signs_the_client_out() {
        let mut session = identified();
        assert!(matches!(session.reject()[0], Out::Close { code: 4004, .. }));
    }

    #[test]
    fn broken_frames_close_resumably_and_never_panic() {
        for bad in [
            r#"{"op":257}"#,
            r#"{"op":258,"d":{"token":"t"}}"#,
            r#"{"op":18446744073709551615}"#,
            "",
            "not json",
            "[]",
            r#"{"d":1}"#,
            r#"{"op":"x"}"#,
        ] {
            let (mut session, _) = Session::open();
            assert!(
                matches!(session.on_frame(bad)[0], Out::Close { code: 4000, .. }),
                "{bad}"
            );
        }
        let (mut session, _) = Session::open();
        assert!(matches!(
            session.on_frame(r#"{"op":2,"d":{}}"#)[0],
            Out::Close { code: 4004, .. }
        ));
    }

    #[test]
    fn other_client_ops_are_offered_to_areas_only_after_ready() {
        let (mut session, _) = Session::open();
        assert!(session
            .on_frame(r#"{"op":14,"d":{"subscriptions":{}}}"#)
            .is_empty());
        let mut session = identified();
        session.ready(json!({}));
        assert_eq!(
            session.on_frame(r#"{"op":14,"d":{"subscriptions":{}}}"#),
            vec![Out::Op {
                op: 14,
                data: json!({"subscriptions": {}})
            }]
        );
    }
}
