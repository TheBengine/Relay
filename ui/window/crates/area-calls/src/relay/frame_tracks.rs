// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/voice/RelayFrameTracks.ts

// Pictures decoded in Relay, shown by the browser. Each stream has a few buffers shared with WebView2 ("slots"): a slot
// arrives once, then a short `frame` event names the slot of each picture. The bytes become a `VideoFrame` of a
// `MediaStreamTrackGenerator`, which `<video>` plays. A test build sends the pixels along instead.

use super::participants::{relay_stream_key, VideoSource};
use base::Str;
use host::log::Logger;
use js_sys::{ArrayBuffer, Function, Object, Promise, Reflect, Uint8Array};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use ::state::users;
use view::prelude::*;
use web_sys::MediaStreamTrack;

const LOGGER: Logger = Logger::new("RelayFrameTracks");

struct Sink {
    track: MediaStreamTrack,
    writer: JsValue,
    /// A picture is being written; those that come meanwhile are left out.
    busy: Cell<bool>,
    /// The height of the newest picture; the track itself does not tell it.
    height: Cell<u32>,
}

/// `StreamTrackInfo`
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TrackInfo {
    pub height: u32,
    pub fps: u32,
}

#[derive(Default)]
pub struct FrameTracks {
    streams: RefCell<HashMap<Str, Rc<Sink>>>,
    slots: RefCell<HashMap<(Str, u32), ArrayBuffer>>,
    listener: RefCell<Option<Listener>>,
}

rx::store!(pub fn frame_tracks() -> FrameTracks = FrameTracks::default(););

fn field(of: &JsValue, name: &str) -> Option<JsValue> {
    Reflect::get(of, &name.into()).ok().filter(|value| !value.is_undefined() && !value.is_null())
}
fn method(of: &JsValue, name: &str, arg: Option<&JsValue>) -> Result<JsValue, JsValue> {
    let method: Function = Reflect::get(of, &name.into())?.dyn_into()?;
    match arg {
        Some(arg) => method.call1(of, arg),
        None => method.call0(of),
    }
}
/// `new globalThis[name](...args)`
fn construct(name: &str, args: &[&JsValue]) -> Result<JsValue, JsValue> {
    let class: Function = Reflect::get(&js_sys::global(), &name.into())?.dyn_into()?;
    Reflect::construct(&class, &args.iter().copied().collect())
}

fn make_sink() -> Result<Sink, JsValue> {
    let init = Object::new();
    Reflect::set(&init, &"kind".into(), &"video".into())?;
    let track = construct("MediaStreamTrackGenerator", &[&init])?;
    let writer = method(&Reflect::get(&track, &"writable".into())?, "getWriter", None)?;
    Ok(Sink { track: track.unchecked_into(), writer, busy: Cell::new(false), height: Cell::new(0) })
}

fn make_frame(data: &Uint8Array, width: f64, height: f64, timestamp: f64) -> Result<JsValue, JsValue> {
    let init = Object::new();
    for (name, value) in [("codedWidth", width), ("codedHeight", height), ("timestamp", timestamp)] {
        Reflect::set(&init, &name.into(), &value.into())?;
    }
    Reflect::set(&init, &"format".into(), &"RGBA".into())?;
    construct("VideoFrame", &[data, &init])
}

fn decode_base64(text: &str) -> Option<Uint8Array> {
    let binary = dom::window().atob(text).ok()?;
    let bytes: Vec<u8> = binary.chars().map(|it| it as u8).collect();
    Some(Uint8Array::from(bytes.as_slice()))
}

fn quietly(done: Result<JsValue, JsValue>, then: impl FnOnce(bool) + 'static) {
    match done {
        Ok(promise) => view::spawn(async move {
            then(wasm_bindgen_futures::JsFuture::from(Promise::resolve(&promise)).await.is_ok());
        }),
        Err(_) => then(false),
    }
}

impl FrameTracks {
    pub fn start(&'static self) {
        host::relay::on_topic("call", |event| match event.get("type").and_then(Value::as_str) {
            Some("frame") => self.on_frame(event),
            Some("stream") if event.get("active").and_then(Value::as_bool) == Some(false) => {
                // Our own picture follows what Relay says it sends: a still screen sends no new pictures for a while.
                let user = event.get("userId").and_then(Value::as_str).and_then(|id| id.parse().ok());
                if user != untracked(|| users().current_user_id()) {
                    self.end(event.get("stream").and_then(Value::as_str).unwrap_or_default());
                }
            }
            Some("state") => {
                let Some(me) = untracked(|| users().current_user_id()) else { return };
                for (flag, source) in [("camera", VideoSource::Camera), ("sharing", VideoSource::ScreenShare)] {
                    if event.get(flag).and_then(Value::as_bool) != Some(true) {
                        self.end(&relay_stream_key(me, source));
                    }
                }
            }
            _ => {}
        })
        .forever();
        let buffers = field(&dom::window(), "chrome").and_then(|chrome| field(&chrome, "webview"));
        *self.listener.borrow_mut() = buffers.map(|buffers| {
            Listener::new(buffers.unchecked_ref(), "sharedbufferreceived", |event: JsValue| self.on_shared_buffer(&event))
        });
    }

    /// The track of a stream (`<user>:camera` or `<user>:screen`), made when it is first asked for.
    pub fn track(&self, stream: &Str) -> Option<MediaStreamTrack> {
        if let Some(sink) = self.streams.borrow().get(stream) {
            return Some(sink.track.clone());
        }
        match make_sink() {
            Ok(sink) => {
                let track = sink.track.clone();
                self.streams.borrow_mut().insert(stream.clone(), Rc::new(sink));
                Some(track)
            }
            Err(error) => {
                LOGGER.error(format!("This window cannot show call video: {error:?}"));
                None
            }
        }
    }
    /// What the pictures of a stream measure, once some have come.
    pub fn info(&self, stream: &Str) -> Option<TrackInfo> {
        let sink = self.streams.borrow().get(stream).cloned()?;
        let settings = method(&sink.track, "getSettings", None).ok()?;
        let fps = field(&settings, "frameRate").and_then(|value| value.as_f64()).unwrap_or(0.0).round() as u32;
        (sink.height.get() > 0).then(|| TrackInfo { height: sink.height.get(), fps })
    }
    /// The stream ended.
    pub fn end(&self, stream: &str) {
        self.slots.borrow_mut().retain(|(of, _), _| **of != *stream);
        let sink = self.streams.borrow_mut().remove(stream);
        if let Some(sink) = sink {
            quietly(method(&sink.writer, "close", None), |_| {});
            sink.track.stop();
        }
    }
    pub fn end_all(&self) {
        let streams: Vec<Str> = self.streams.borrow().keys().cloned().collect();
        streams.iter().for_each(|stream| self.end(stream));
        self.slots.borrow_mut().clear();
    }

    fn on_shared_buffer(&self, event: &JsValue) {
        let about = field(event, "additionalData").and_then(|about| {
            Some((field(&about, "stream")?.as_string()?, field(&about, "slot")?.as_f64()?))
        });
        let buffer = method(event, "getBuffer", None).ok().and_then(|buffer| buffer.dyn_into::<ArrayBuffer>().ok());
        if let (Some((stream, slot)), Some(buffer)) = (about, buffer) {
            self.slots.borrow_mut().insert((stream.into(), slot as u32), buffer);
        }
    }

    fn on_frame(&self, event: &Value) {
        let number = |name: &str| event.get(name).and_then(Value::as_f64);
        let Some(stream) = event.get("stream").and_then(Value::as_str) else { return };
        let stream = Str::from(stream.to_owned());
        let slot = number("slot").unwrap_or(0.0) as u32;
        let (width, height) = (number("width").unwrap_or(0.0), number("height").unwrap_or(0.0));
        let bytes = width * height * 4.0;
        let inline = event.get("data").and_then(Value::as_str);
        let data = match inline {
            Some(text) => decode_base64(text),
            None => {
                let slots = self.slots.borrow();
                let buffer = slots.get(&(stream.clone(), slot)).filter(|buffer| f64::from(buffer.byte_length()) >= bytes);
                buffer.map(|buffer| Uint8Array::new_with_byte_offset_and_length(buffer, 0, bytes as u32))
            }
        };
        let sink = self.streams.borrow().get(&stream).cloned();
        // Nobody shows this stream yet, or the last picture is still being written: left out.
        if let (Some(data), Some(sink)) = (data.filter(|data| f64::from(data.length()) >= bytes), sink) {
            if bytes > 0.0 && !sink.busy.get() {
                match make_frame(&data, width, height, number("timestampUs").unwrap_or(0.0)) {
                    Ok(frame) => {
                        sink.busy.set(true);
                        sink.height.set(height as u32);
                        quietly(method(&sink.writer, "write", Some(&frame)), move |written| {
                            if !written {
                                let _ = method(&frame, "close", None);
                            }
                            sink.busy.set(false);
                        });
                    }
                    Err(error) => LOGGER.error(format!("A picture could not be shown: {error:?}")),
                }
            }
        }
        // The bytes are copied by now.
        if inline.is_none() {
            view::spawn(async move {
                let _ = host::relay::invoke::<Value>("call.frameAck", &json!({ "stream": &*stream, "slot": slot })).await;
            });
        }
    }
}
