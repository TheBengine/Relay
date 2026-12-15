//! Call video into the page (Windows, `native-rtc`).
//!
//! Rust keeps decoding (keys stay in Rust). Each video stream gets a few
//! WebView2 shared buffers; the bookkeeping is `relay_fluxer_bridge::voice::
//! frames`. On every bridge pass the newest decoded frame of each stream is
//! copied into a free slot on the window's thread, then a `frame` event names
//! the slot and the page turns it into a `VideoFrame` (RelayFrameTracks.ts)
//! and acks it with `call.frameAck`. When every slot is busy the frame is
//! skipped, so a slow page never holds up decoding.

use super::Core;
use crate::rtc::RtcSession;
use relay_fluxer_bridge::ids::Kind;
use relay_fluxer_bridge::voice::frames::{self, Frames, Write};
use relay_fluxer_bridge::world::OWN_USER_KEY;
use relay_fluxer_bridge::Ids;
use std::collections::{HashMap, HashSet};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

/// A queued write can also be dropped when the WebView closes. Report
/// failures to this stream instance only, even after a call restarts.
struct PendingWrite {
    failed: Arc<AtomicUsize>,
    bit: usize,
}

impl PendingWrite {
    fn complete(mut self) {
        self.bit = 0;
    }
}

impl Drop for PendingWrite {
    fn drop(&mut self) {
        if self.bit != 0 {
            self.failed.fetch_or(self.bit, Ordering::Release);
        }
    }
}

/// One stream the page knows about.
struct Shown {
    user: String,
    camera: bool,
    /// Timestamp of the last frame sent, so one frame is not sent twice.
    last: Option<i64>,
    last_slot: u32,
    failed: Arc<AtomicUsize>,
}

#[derive(Default)]
pub(super) struct VideoOut {
    frames: Frames,
    shown: HashMap<String, Shown>,
}

impl VideoOut {
    /// Send what is new since the last pass. `server_id` is the call's server.
    pub(super) fn tick(&mut self, core: &mut Core, server_id: &str, rtc: &RtcSession) {
        for (stream, shown) in &mut self.shown {
            let failed = shown.failed.swap(0, Ordering::Acquire);
            for slot in 0..frames::SLOTS {
                if failed & (1 << slot) != 0 {
                    self.frames.abandon(stream, slot as u32);
                    if shown.last_slot == slot as u32 {
                        shown.last = None;
                    }
                }
            }
        }
        let mut seen = HashSet::new();
        let own = core
            .server(server_id)
            .map(|bootstrap| bootstrap.user.id.clone());
        for frame in rtc.frames() {
            let camera = frame.kind == "camera";
            // The page knows us by the "self" key (world::Scope::user_id), not
            // by "<server>/<id>": without this our own camera and screen share
            // preview never reached the page and our own tile stayed black.
            let key = if own.as_deref() == Some(frame.user_id.as_str()) {
                OWN_USER_KEY.to_owned()
            } else {
                format!("{server_id}/{}", frame.user_id)
            };
            let Some(user) = Ids::existing(&*core.ids(), Kind::User, &key) else {
                continue;
            };
            let stream = frames::stream_key(&user, camera);
            seen.insert(stream.clone());
            let shown = self.shown.entry(stream.clone()).or_insert_with(|| {
                core.deliver(&frames::stream_event(&stream, &user, camera, true).to_json());
                Shown {
                    user: user.clone(),
                    camera,
                    last: None,
                    last_slot: 0,
                    failed: Arc::default(),
                }
            });
            if shown.last == Some(frame.timestamp_us) {
                continue;
            }
            let [width, height] = frame.image.size;
            let (Ok(w), Ok(h)) = (u32::try_from(width), u32::try_from(height)) else {
                continue;
            };
            let bytes = width.saturating_mul(height).saturating_mul(4);
            let (slot, post) = match self.frames.begin(&stream, bytes) {
                // Try again with the next decoded frame.
                Write::Drop => continue,
                Write::Reuse(slot) => (slot, None),
                Write::Post { slot, bytes } => (slot, Some(bytes)),
            };
            shown.last = Some(frame.timestamp_us);
            shown.last_slot = slot;
            let pending = PendingWrite {
                failed: shown.failed.clone(),
                bit: 1 << slot,
            };
            let event = frames::frame_event(&stream, slot, w, h, frame.timestamp_us)
                .to_json()
                .to_string();
            let image = frame.image;
            crate::web_shell::with_webview(Box::new(move |view| {
                if let Err(error) = page::write(view, &stream, slot, post, image.as_raw(), &event) {
                    eprintln!("relay-web: call video to the page: {error}");
                } else {
                    pending.complete();
                }
            }));
        }
        let ended: Vec<String> = self
            .shown
            .keys()
            .filter(|stream| !seen.contains(*stream))
            .cloned()
            .collect();
        for stream in ended {
            self.end(core, &stream);
        }
    }

    /// Re-announce active streams and re-post their shared buffers when the call
    /// view attaches after frames started (or reloads mid-call).
    pub(super) fn announce(&mut self, core: &mut Core) {
        if self.shown.is_empty() {
            return;
        }
        self.frames.reset();
        for (stream, shown) in &mut self.shown {
            shown.last = None;
            core.deliver(&frames::stream_event(stream, &shown.user, shown.camera, true).to_json());
        }
    }

    /// The page is done with a slot.
    pub(super) fn ack(&mut self, stream: &str, slot: u32) {
        self.frames.ack(stream, slot);
    }

    /// The call ended or video stopped: every stream goes away.
    pub(super) fn reset(&mut self, core: &mut Core) {
        let streams: Vec<String> = self.shown.keys().cloned().collect();
        for stream in streams {
            self.end(core, &stream);
        }
        self.frames.reset();
    }

    fn end(&mut self, core: &mut Core, stream: &str) {
        if let Some(shown) = self.shown.remove(stream) {
            core.deliver(&frames::stream_event(stream, &shown.user, shown.camera, false).to_json());
        }
        self.frames.end(stream);
        let stream = stream.to_owned();
        crate::web_shell::with_webview(Box::new(move |_| page::close(&stream)));
    }
}

/// The window's side: runs on the UI thread, which owns the WebView2 objects.
mod page {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment12, ICoreWebView2SharedBuffer, ICoreWebView2_17,
        COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_ONLY,
    };
    use windows_core_wv::{Interface, HSTRING};
    use wry::WebViewExtWindows;

    struct Slot {
        buffer: ICoreWebView2SharedBuffer,
        data: *mut u8,
        size: usize,
    }

    thread_local! {
        static SLOTS: RefCell<HashMap<(String, u32), Slot>> = RefCell::new(HashMap::new());
    }

    /// Copy `pixels` into the slot (making and posting its buffer first when
    /// `post` says so), then tell the page with `event`.
    pub(super) fn write(
        view: &wry::WebView,
        stream: &str,
        slot: u32,
        post: Option<usize>,
        pixels: &[u8],
        event: &str,
    ) -> Result<(), String> {
        SLOTS.with(|slots| {
            let mut slots = slots.borrow_mut();
            let key = (stream.to_owned(), slot);
            if let Some(bytes) = post {
                if let Some(old) = slots.remove(&key) {
                    // SAFETY: a WebView2 call on the thread that owns the WebView.
                    let _ = unsafe { old.buffer.Close() };
                }
                slots.insert(key.clone(), new_slot(view, stream, slot, bytes)?);
            }
            let target = slots
                .get(&key)
                .ok_or_else(|| format!("slot {slot} of {stream} was never posted"))?;
            if pixels.len() > target.size {
                return Err(format!(
                    "frame of {} bytes in a {} byte slot",
                    pixels.len(),
                    target.size
                ));
            }
            // SAFETY: `data` points at `size` bytes owned by `buffer`, which
            // stays open while it is in SLOTS; the page only reads it.
            unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), target.data, pixels.len()) };
            Ok(())
        })?;
        view.evaluate_script(&format!(
            "window.__relayHost&&window.__relayHost.deliver({event})"
        ))
        .map_err(|error| error.to_string())
    }

    fn new_slot(
        view: &wry::WebView,
        stream: &str,
        slot: u32,
        bytes: usize,
    ) -> Result<Slot, String> {
        let environment = view
            .environment()
            .cast::<ICoreWebView2Environment12>()
            .map_err(|error| format!("WebView2 is too old for shared buffers: {error}"))?;
        let webview = view
            .webview()
            .cast::<ICoreWebView2_17>()
            .map_err(|error| format!("WebView2 is too old for shared buffers: {error}"))?;
        // SAFETY: WebView2 calls on the thread that owns the WebView.
        unsafe {
            let buffer = environment
                .CreateSharedBuffer(bytes as u64)
                .map_err(|error| format!("cannot make a {bytes} byte buffer: {error}"))?;
            let mut data = std::ptr::null_mut();
            buffer
                .Buffer(&mut data)
                .map_err(|error| format!("cannot open the buffer: {error}"))?;
            let extra =
                HSTRING::from(serde_json::json!({"stream": stream, "slot": slot}).to_string());
            webview
                .PostSharedBufferToScript(
                    &buffer,
                    COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_ONLY,
                    &extra,
                )
                .map_err(|error| format!("cannot hand the buffer to the page: {error}"))?;
            Ok(Slot {
                buffer,
                data,
                size: bytes,
            })
        }
    }

    /// The stream ended: close its buffers (the page drops its views of them).
    pub(super) fn close(stream: &str) {
        SLOTS.with(|slots| {
            slots.borrow_mut().retain(|(owner, _), slot| {
                if owner != stream {
                    return true;
                }
                // SAFETY: a WebView2 call on the thread that owns the WebView.
                let _ = unsafe { slot.buffer.Close() };
                false
            });
        });
    }
}

#[test]
fn dropped_webview_tasks_release_only_their_own_slots() {
    let failed = Arc::new(AtomicUsize::new(0));
    let pending = |slot: u32| PendingWrite {
        failed: failed.clone(),
        bit: 1usize << slot,
    };
    drop(pending(0));
    pending(1).complete();
    drop(pending(2));
    assert_eq!(failed.load(Ordering::Acquire), 0b101);
}
