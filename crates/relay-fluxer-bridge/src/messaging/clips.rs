//! Voice messages recorded in Rust. The WebView has no microphone, so
//! Fluxer's voice message window (patched, see
//! `ui/fluxer-patches/messaging/0002-voice-messages-in-rust.patch`) asks
//! Relay to record through `relay.invoke`:
//!
//! - `clips.start {}` starts Relay's recorder (plain microphone capture, the
//!   same as the egui client's voice messages).
//! - while recording, events on topic `clips`: `{"level": 0.0..1.0}`.
//! - `clips.stop {}` stops and answers `{"url", "duration_ms"}`: the take as
//!   Ogg Opus on the page origin, for the window's review and trim view.
//! - `clips.send {channel_id, start_ms, end_ms}` cuts, encodes, encrypts and
//!   sends the take as a Relay voice message (`.rvc`).
//! - `clips.discard {}` drops the take.
use super::routes::{self, Conversation, Directory};
use crate::Ids;
use serde_json::{json, Value};

/// The shortest message sent (`voice_clips::MIN_MESSAGE_MS`).
pub const MIN_MESSAGE_MS: u64 = 500;
/// The longest take (`relay_protocol::voice_clip::MAX_MESSAGE_MS`).
pub const MAX_MESSAGE_MS: u64 = 300_000;
/// Events topic for levels.
pub const TOPIC: &str = "clips";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipCall {
    Start,
    Stop,
    Send {
        conversation: Conversation,
        start_ms: u64,
        end_ms: Option<u64>,
    },
    Discard,
}

/// Why a call is refused, as the `relay.invoke` error `{code, message,
/// field}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub code: &'static str,
    pub message: &'static str,
    pub field: Option<&'static str>,
}

impl Refused {
    pub fn json(&self) -> Value {
        json!({"code": self.code, "message": self.message, "field": self.field})
    }
}

fn bad(message: &'static str, field: &'static str) -> Refused {
    Refused {
        code: "bad_request",
        message,
        field: Some(field),
    }
}

/// `None` for methods outside `clips.*`.
pub fn parse(
    method: &str,
    params: &Value,
    ids: &dyn Ids,
    directory: &dyn Directory,
) -> Option<Result<ClipCall, Refused>> {
    let call = match method {
        "clips.start" => Ok(ClipCall::Start),
        "clips.stop" => Ok(ClipCall::Stop),
        "clips.discard" => Ok(ClipCall::Discard),
        "clips.send" => send(params, ids, directory),
        _ if method.starts_with("clips.") => Err(Refused {
            code: "unknown_method",
            message: "Relay does not know this voice message action.",
            field: None,
        }),
        _ => return None,
    };
    Some(call)
}

fn ms(params: &Value, name: &'static str) -> Result<Option<u64>, Refused> {
    match &params[name] {
        Value::Null => Ok(None),
        value => value
            .as_f64()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| Some(v.round() as u64))
            .ok_or_else(|| bad("This must be a time in milliseconds.", name)),
    }
}

fn send(params: &Value, ids: &dyn Ids, directory: &dyn Directory) -> Result<ClipCall, Refused> {
    let conversation = params["channel_id"]
        .as_str()
        .and_then(|channel| routes::conversation(ids, directory, channel))
        .ok_or_else(|| bad("This conversation is not open on this PC.", "channel_id"))?;
    let start_ms = ms(params, "start_ms")?.unwrap_or(0);
    let end_ms = ms(params, "end_ms")?;
    if end_ms.is_some_and(|end| end <= start_ms) {
        return Err(bad("The end must come after the start.", "end_ms"));
    }
    Ok(ClipCall::Send {
        conversation,
        start_ms,
        end_ms,
    })
}

/// The part of a take of `duration_ms` to send, as sample indexes at
/// `rate`. Refused when it is shorter than a voice message may be.
pub fn cut(
    start_ms: u64,
    end_ms: Option<u64>,
    duration_ms: u64,
    rate: u32,
) -> Result<std::ops::Range<usize>, Refused> {
    let end = end_ms.unwrap_or(duration_ms).min(duration_ms);
    let start = start_ms.min(end);
    if end - start < MIN_MESSAGE_MS {
        return Err(bad(
            "A voice message needs at least half a second.",
            "end_ms",
        ));
    }
    let at = |ms: u64| (ms * u64::from(rate) / 1000) as usize;
    Ok(at(start)..at(end))
}

/// A `clips` event with the current input level, 0 to 1.
pub fn level_event(level: f32) -> Value {
    let level = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    json!({"level": (f64::from(level) * 1000.0).round() / 1000.0})
}

/// The answer to `clips.stop`.
pub fn stopped(origin: &str, token: &str, duration_ms: u64) -> Value {
    json!({
        "url": super::media::clip_url(origin, token),
        "duration_ms": duration_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messaging::routes::tests::{fixture, general, Dir};

    #[test]
    fn calls_are_read_and_checked() {
        let f = fixture();
        let c = f.channel.clone();
        assert_eq!(
            parse("clips.start", &Value::Null, &f.ids, &Dir),
            Some(Ok(ClipCall::Start))
        );
        assert_eq!(parse("files.save", &Value::Null, &f.ids, &Dir), None);
        assert_eq!(
            parse("clips.nope", &Value::Null, &f.ids, &Dir)
                .unwrap()
                .unwrap_err()
                .code,
            "unknown_method"
        );
        assert_eq!(
            parse(
                "clips.send",
                &json!({"channel_id": c, "start_ms": 250.4, "end_ms": 4000}),
                &f.ids,
                &Dir
            ),
            Some(Ok(ClipCall::Send {
                conversation: general(&f),
                start_ms: 250,
                end_ms: Some(4000)
            }))
        );
        for (params, field) in [
            (json!({"channel_id": "1"}), "channel_id"),
            (json!({"channel_id": c, "start_ms": -1}), "start_ms"),
            (
                json!({"channel_id": c, "start_ms": 5, "end_ms": 5}),
                "end_ms",
            ),
        ] {
            let refused = parse("clips.send", &params, &f.ids, &Dir)
                .unwrap()
                .unwrap_err();
            assert_eq!(refused.field, Some(field), "{params}");
            assert_eq!(refused.json()["code"], "bad_request");
        }
    }

    #[test]
    fn cuts_are_sample_ranges_and_never_too_short() {
        assert_eq!(cut(0, None, 2000, 48_000).unwrap(), 0..96_000);
        assert_eq!(cut(500, Some(1500), 2000, 1000).unwrap(), 500..1500);
        assert_eq!(cut(500, Some(9000), 2000, 1000).unwrap(), 500..2000);
        assert!(cut(1800, None, 2000, 48_000).is_err());
        assert!(cut(5000, None, 2000, 48_000).is_err());
    }

    #[test]
    fn levels_and_stop_answers() {
        assert_eq!(level_event(0.12345), json!({"level": 0.123}));
        assert_eq!(level_event(f32::NAN), json!({"level": 0.0}));
        assert_eq!(level_event(3.0), json!({"level": 1.0}));
        let answer = stopped("http://o", "abc", 1200);
        assert_eq!(answer["url"], "http://o/media/clips/abc");
        assert_eq!(
            super::super::media::parse("/media/clips/abc"),
            Some(super::super::media::MediaRequest::Clip("abc".into()))
        );
    }
}
