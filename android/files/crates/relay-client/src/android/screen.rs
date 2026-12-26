//! The phone's screen in a call. The app asks the person, holds what Android
//! answered and hands over the pictures and the sound (`Screen.kt`).
use crate::capture::{CaptureOptions, CaptureSource, QuietSource, QuietStep, SourceKind};
use image::{DynamicImage, RgbaImage};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The person ended it outside Relay; nothing to tell them about.
pub(crate) const ENDED: &str = "The phone's screen is no longer shared.";

/// More pictures than this make a phone hot and are seldom worth the data.
pub(crate) const MOST_PICTURES: u32 = 30;

/// `Window`, because it can come with its sound; a PC's whole screen cannot.
pub(crate) fn source() -> CaptureSource {
    CaptureSource {
        id: "window:phone".into(),
        name: "This phone".into(),
        kind: SourceKind::Window,
        width: 0,
        height: 0,
    }
}

struct Newest {
    /// Which capture the pictures are for. A new one can begin before the one
    /// it replaces has ended.
    capture: i32,
    picture: Option<RgbaImage>,
    problem: Option<String>,
}

static NEWEST: Mutex<Newest> = Mutex::new(Newest { capture: 0, picture: None, problem: None });
static CAME: Condvar = Condvar::new();

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|held| held.into_inner())
}

/// The call wants the screen or no longer does. Between two captures of one
/// share, as after a lost connection, the person is not asked again.
pub(crate) fn wanted(on: bool) {
    static WANTED: AtomicBool = AtomicBool::new(false);
    if WANTED.swap(on, Ordering::AcqRel) && !on {
        end();
    }
}

pub(crate) fn end() {
    super::tell("screen.end", Value::Null);
}

struct Opened(i32);
impl Drop for Opened {
    fn drop(&mut self) {
        let mut newest = held(&NEWEST);
        if newest.capture == self.0 {
            newest.picture = None;
        }
        drop(newest);
        super::tell("screen.close", self.0.into());
    }
}

/// Starts the pictures of what the person agreed to share. The result gives one
/// at each call: a new one, or now and then the last again while nothing moves.
pub(crate) fn open(
    options: CaptureOptions,
    stop: Arc<AtomicBool>,
) -> Result<(impl FnMut() -> Result<DynamicImage, String>, String), String> {
    let capture = {
        let mut newest = held(&NEWEST);
        *newest = Newest { capture: newest.capture.wrapping_add(1), picture: None, problem: None };
        newest.capture
    };
    let opened = Opened(capture);
    let (long, short) = options.quality.dimensions();
    let answer = phone::ask("screen.open", json!({
        "capture": capture,
        "long": long,
        "short": short,
        "fps": options.normalized().fps.min(MOST_PICTURES),
    }))
    .unwrap_or_default();
    if let Some(problem) = answer["problem"].as_str() {
        return Err(problem.into());
    }
    let format = answer["format"].as_str().ok_or(ENDED)?.to_owned();
    let mut quiet = QuietSource::new(Instant::now());
    let mut last = None;
    let next = move || {
        let _open = &opened;
        let mut newest = held(&NEWEST);
        loop {
            if newest.capture != capture {
                return Err(ENDED.into());
            }
            if let Some(problem) = newest.problem.take() {
                return Err(problem);
            }
            if let Some(picture) = newest.picture.take() {
                drop(newest);
                quiet.frame(Instant::now());
                let picture = DynamicImage::ImageRgba8(picture);
                last = Some(picture.clone());
                return Ok(picture);
            }
            if stop.load(Ordering::Acquire) {
                return Err("Screen request cancelled".into());
            }
            match (quiet.step(Instant::now()), &last) {
                (QuietStep::Failed, _) => return Err("The phone gave no picture of its screen. Share it again.".into()),
                (QuietStep::Repeat, Some(last)) => return Ok(last.clone()),
                _ => {}
            }
            newest = CAME
                .wait_timeout(newest, Duration::from_millis(50))
                .unwrap_or_else(|held| held.into_inner())
                .0;
        }
    };
    Ok((next, format))
}

/// Android or the person ended it, whatever the call wants.
pub(super) fn ended() {
    held(&NEWEST).problem = Some(ENDED.into());
    CAME.notify_all();
}

/// A picture of the screen, on the app's thread. The newest always wins: it may
/// be the last one for a long time.
pub(super) fn arrived(capture: i32, bytes: &[u8], row: usize, width: usize, height: usize) {
    let wide = width * 4;
    if width == 0 || height == 0 || row < wide || (height - 1) * row + wide > bytes.len() {
        return;
    }
    if held(&NEWEST).capture != capture {
        return;
    }
    let mut pixels = Vec::with_capacity(wide * height);
    for y in 0..height {
        pixels.extend_from_slice(&bytes[y * row..y * row + wide]);
    }
    let mut newest = held(&NEWEST);
    if newest.capture == capture {
        newest.picture = RgbaImage::from_raw(width as u32, height as u32, pixels);
        CAME.notify_all();
    }
}

/// 20 ms of stereo at 48 kHz, as the call takes it.
pub(super) const SAMPLES: usize = 960 * 2;

/// Of what the shared apps play.
pub struct ProcessAudioFrame {
    pub samples: Vec<i16>,
    pub timestamp_us: i64,
}

struct Listener {
    sender: SyncSender<ProcessAudioFrame>,
    on: Arc<AtomicBool>,
    since: Instant,
}
static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

/// The sound that goes with the screen. Android leaves out calls, and apps that
/// do not allow it. Without permission for it the share is silent.
pub struct ProcessAudioSession(Arc<AtomicBool>);

impl ProcessAudioSession {
    pub fn start(_: &CaptureSource, sender: SyncSender<ProcessAudioFrame>) -> Result<Self, String> {
        let on = Arc::new(AtomicBool::new(true));
        *held(&LISTENER) = Some(Listener { sender, on: on.clone(), since: Instant::now() });
        super::tell("screen.sound", true.into());
        Ok(Self(on))
    }
    pub fn is_active(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    pub fn take_error(&self) -> Option<String> {
        None
    }
    pub fn cancel(&self) {
        if !self.0.swap(false, Ordering::AcqRel) {
            return;
        }
        let mut listener = held(&LISTENER);
        if listener.as_ref().is_some_and(|listener| Arc::ptr_eq(&listener.on, &self.0)) {
            *listener = None;
            drop(listener);
            super::tell("screen.sound", false.into());
        }
    }
}

impl Drop for ProcessAudioSession {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub(super) fn heard(samples: Vec<i16>) {
    if let Some(listener) = held(&LISTENER).as_ref() {
        let timestamp_us = listener.since.elapsed().as_micros() as i64;
        // Nobody takes it while the connection is away; old sound is of no use.
        let _ = listener.sender.try_send(ProcessAudioFrame { samples, timestamp_us });
    }
}
