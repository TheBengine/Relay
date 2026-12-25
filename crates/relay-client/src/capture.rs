//! Explicit native capture with selectable sources, bounded frames and measured pacing.
//! Enumeration does not capture pixels or start a camera stream.

use image::{imageops::FilterType, DynamicImage};
use relay_protocol::MAX_FRAME_BYTES;
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub const MAX_VIDEO_WIDTH: u32 = 3840;
pub const MAX_VIDEO_HEIGHT: u32 = 2160;
pub const MAX_VIDEO_PIXELS: u64 = MAX_VIDEO_WIDTH as u64 * MAX_VIDEO_HEIGHT as u64;

pub fn valid_video_dimensions(width: u32, height: u32) -> bool {
    width > 0
        && height > 0
        && width <= MAX_VIDEO_WIDTH
        && height <= MAX_VIDEO_HEIGHT
        && u64::from(width) * u64::from(height) <= MAX_VIDEO_PIXELS
}

/// What may be captured. Larger than what is sent: a 5120×1440 display is
/// shared too, scaled to the chosen quality.
#[cfg_attr(not(all(windows, feature = "native-rtc")), allow(dead_code))]
pub(crate) fn valid_capture_dimensions(width: u32, height: u32) -> bool {
    width > 0
        && height > 0
        && width <= 8192
        && height <= 8192
        && u64::from(width) * u64::from(height) <= 7680 * 4320
}

/// Pacing for a source that delivers a picture only when it changes, as
/// Windows does for screens and windows. Silence after the first picture means
/// that nothing moved, so the last one is sent again: a still screen stays
/// shared, somebody who joins gets a picture, and a lost last frame is healed.
#[cfg_attr(not(all(windows, feature = "native-rtc")), allow(dead_code))]
pub(crate) struct QuietSource {
    since: Instant,
    started: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(all(windows, feature = "native-rtc")), allow(dead_code))]
pub(crate) enum QuietStep {
    Wait,
    Repeat,
    Failed,
}
#[cfg_attr(not(all(windows, feature = "native-rtc")), allow(dead_code))]
impl QuietSource {
    pub const POLL: Duration = Duration::from_millis(2);
    const REPEAT: Duration = Duration::from_millis(500);
    const FIRST_FRAME: Duration = Duration::from_secs(5);

    pub fn new(now: Instant) -> Self {
        Self { since: now, started: false }
    }
    pub fn frame(&mut self, now: Instant) {
        self.since = now;
        self.started = true;
    }
    pub fn step(&mut self, now: Instant) -> QuietStep {
        let quiet = now.saturating_duration_since(self.since);
        if !self.started {
            if quiet > Self::FIRST_FRAME { QuietStep::Failed } else { QuietStep::Wait }
        } else if quiet >= Self::REPEAT {
            self.since = now;
            QuietStep::Repeat
        } else {
            QuietStep::Wait
        }
    }
}

#[cfg(test)]
#[test]
fn a_still_screen_stays_shared() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut quiet = QuietSource::new(start);
    assert_eq!(quiet.step(at(4_900)), QuietStep::Wait);
    assert_eq!(quiet.step(at(5_100)), QuietStep::Failed);
    quiet.frame(at(100));
    assert_eq!(quiet.step(at(400)), QuietStep::Wait);
    // Ten minutes without any change: two pictures each second, never an error.
    let mut repeats = 0;
    for ms in (400..600_100).step_by(2) {
        match quiet.step(at(ms)) {
            QuietStep::Repeat => repeats += 1,
            step => assert_eq!(step, QuietStep::Wait),
        }
    }
    assert_eq!(repeats, 1_199);
}

/// When the next picture is due. Each one has its place on a steady beat, so a
/// sleep that lasts a little too long delays one picture and not all after it.
/// Counted from the picture before, 60 a second became 55 and 30 became 28.
struct Pace {
    due: Instant,
}
impl Pace {
    fn new(now: Instant) -> Self {
        Self { due: now }
    }
    fn after(&mut self, now: Instant, interval: Duration) -> Instant {
        self.due += interval;
        // Too late by a whole picture: go on from here, never hurry to catch up.
        if now > self.due + interval {
            self.due = now;
        }
        self.due
    }
}

#[cfg(test)]
#[test]
fn late_sleeps_do_not_lower_the_rate() {
    let start = Instant::now();
    for fps in [15, 24, 30, 60] {
        let interval = Duration::from_secs(1) / fps;
        let (mut now, mut pictures) = (start, 0_u32);
        let mut pace = Pace::new(now);
        while now < start + Duration::from_secs(10) {
            pictures += 1;
            // Half a millisecond of work, and each sleep ends 1.5 ms late.
            now += Duration::from_micros(500);
            now = pace.after(now, interval).max(now) + Duration::from_micros(1_500);
        }
        assert!(pictures.abs_diff(fps * 10) <= 1, "{pictures} pictures in 10 s at {fps}");
    }
    // After a second's stop: one picture at once, then the beat again.
    let interval = Duration::from_millis(20);
    let mut pace = Pace::new(start);
    let late = start + Duration::from_secs(1);
    assert_eq!(pace.after(late, interval), late);
    assert_eq!(pace.after(late, interval), late + interval);
}

#[cfg(test)]
#[test]
fn ultrawide_displays_can_be_shared() {
    assert!(valid_capture_dimensions(5120, 1440));
    assert!(valid_capture_dimensions(7680, 4320));
    assert!(valid_capture_dimensions(1, 1));
    assert!(!valid_capture_dimensions(0, 1080));
    assert!(!valid_capture_dimensions(8192, 8192));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceKind {
    Monitor,
    Window,
    Camera,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureSource {
    pub id: String,
    pub name: String,
    pub kind: SourceKind,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureQuality {
    P480,
    #[default]
    P720,
    P1080,
    P1440,
    P2160,
    /// Preserve the source dimensions and aspect ratio within the 4K ceiling.
    Source,
}

impl CaptureQuality {
    #[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            Self::P480 => (854, 480),
            Self::P720 => (1280, 720),
            Self::P1080 => (1920, 1080),
            Self::P1440 => (2560, 1440),
            Self::P2160 | Self::Source => (MAX_VIDEO_WIDTH, MAX_VIDEO_HEIGHT),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoBitrate {
    #[default]
    Auto,
    Mbps1,
    Mbps2,
    Mbps4,
    Mbps8,
    Mbps12,
    Mbps20,
    Mbps32,
}

fn normalized_fps(fps: u32) -> u32 {
    match fps {
        0..=15 => 15,
        16..=24 => 24,
        25..=30 => 30,
        _ => 60,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoCodecPreference {
    #[default]
    Auto,
    Software,
    Hardware,
}

/// What the encoder protects first when upload or CPU runs short.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoPriority {
    /// Unchanged behaviour: smooth camera, sharp screen share.
    #[default]
    Auto,
    /// Keep resolution and lower the frame rate first: text and slides stay readable.
    Detail,
    /// Keep the frame rate and lower the resolution first: games and video stay fluid.
    Motion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureOptions {
    pub quality: CaptureQuality,
    pub fps: u32,
    pub jpeg_quality: u8,
    #[serde(default)]
    pub codec: VideoCodecPreference,
    #[serde(default)]
    pub application_audio: bool,
    #[serde(default = "default_adaptive_video")]
    pub adaptive_video: bool,
    #[serde(default)]
    pub bitrate: VideoBitrate,
    #[serde(default)]
    pub priority: VideoPriority,
    /// Screen shares only: send one layered VP9 stream (SVC) so the server can
    /// give viewers on slow connections a smaller layer. Needs the software
    /// encoder, so Automatic uses it.
    #[serde(default)]
    pub layered_screen: bool,
}

fn default_adaptive_video() -> bool { true }

/// Convenience choices reuse the stored quality/rate fields; other capture choices survive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandwidthPreset { Automatic, Balanced, Saver }
impl BandwidthPreset {
    pub fn apply(self, options: &mut CaptureOptions) {
        let (quality, fps, bitrate) = match self {
            Self::Automatic => (CaptureQuality::Source, 60, VideoBitrate::Auto),
            Self::Balanced => (CaptureQuality::P1080, 30, VideoBitrate::Auto),
            Self::Saver => (CaptureQuality::P480, 24, VideoBitrate::Mbps1),
        };
        options.quality=quality;
        options.fps=fps;
        options.bitrate=bitrate;
        options.adaptive_video=true;
    }
    pub fn matches(self, options: CaptureOptions) -> bool {
        let mut expected=options;
        self.apply(&mut expected);
        options==expected
    }
}

impl Default for CaptureOptions {
    fn default() -> Self {
        Self {
            quality: CaptureQuality::P720,
            fps: 30,
            jpeg_quality: 70,
            codec: VideoCodecPreference::Auto,
            application_audio: false,
            adaptive_video: true,
            bitrate: VideoBitrate::Auto,
            priority: VideoPriority::Auto,
            layered_screen: false,
        }
    }
}
impl CaptureOptions {
    /// What a brand-new profile starts with for camera and screen share:
    /// the maintainer's own settings (12 Dec 2026), 1080p at 60 fps with the
    /// quality held instead of lowered automatically. Profiles saved before
    /// keep what they stored; `Default` stays for older files and tests.
    pub fn new_profile() -> Self {
        Self {
            quality: CaptureQuality::P1080,
            fps: 60,
            adaptive_video: false,
            ..Self::default()
        }
    }

    #[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
    pub fn normalized(self) -> Self {
        Self {
            fps: normalized_fps(self.fps),
            jpeg_quality: self.jpeg_quality.clamp(10, 90),
            ..self
        }
    }

    /// Maximum encoder rate. The connection may still send less than this ceiling.
    #[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
    pub fn target_bitrate(self) -> u32 {
        let (width, height) = self.quality.dimensions();
        self.target_bitrate_for(width, height, self.fps)
    }

    /// Use actual output dimensions for Source and adaptive resolution changes.
    #[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
    pub fn target_bitrate_for(self, width: u32, height: u32, fps: u32) -> u32 {
        let manual = match self.bitrate {
            VideoBitrate::Auto => None,
            VideoBitrate::Mbps1 => Some(1_000_000),
            VideoBitrate::Mbps2 => Some(2_000_000),
            VideoBitrate::Mbps4 => Some(4_000_000),
            VideoBitrate::Mbps8 => Some(8_000_000),
            VideoBitrate::Mbps12 => Some(12_000_000),
            VideoBitrate::Mbps20 => Some(20_000_000),
            VideoBitrate::Mbps32 => Some(32_000_000),
        };
        if let Some(bitrate) = manual {
            return bitrate;
        }
        let pixels = u64::from(width) * u64::from(height);
        let base: u64 = if pixels <= 854 * 480 {
            800_000
        } else if pixels <= 1920 * 1080 {
            4_000_000
        } else if pixels <= 2560 * 1440 {
            8_000_000
        } else {
            16_000_000
        };
        (base * u64::from(normalized_fps(fps)) / 30).clamp(100_000, 32_000_000) as u32
    }
}

#[derive(Clone, Debug, Default)]
pub struct CaptureDiagnostics {
    pub actual_width: u32,
    pub actual_height: u32,
    pub target_fps: u32,
    /// Frames accepted by the outgoing bounded queue per second, not receiver FPS.
    pub delivered_fps: f32,
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    pub frames: u64,
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    pub dropped_frames: u64,
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    pub encode_ms: f32,
    pub source: String,
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    pub device_format: String,
    pub video_codec: String,
    pub hardware_latency_ms: Option<f32>,
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    pub adaptive_output: Option<String>,
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    pub adaptive_samples: u64,
    /// Recent outbound RTP payload rate, sampled locally; not the configured ceiling.
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    pub outbound_mbps: Option<f64>,
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    pub outbound_sample_at: Option<Instant>,
    /// What the encoder actually sent recently, from the same RTC samples.
    #[cfg(feature = "native-rtc")]
    pub sent: Option<crate::adaptive_video::SentVideo>,
    /// The options the live publication started with, to compare `sent` against.
    #[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
    pub sent_options: Option<CaptureOptions>,
}

#[derive(Debug)]
pub struct CaptureFrame {
    pub kind: String,
    pub generation: u64,
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub fn enumerate_screen_sources() -> Result<Vec<CaptureSource>, String> {
    let monitors = screenshots::Screen::all().map_err(|e| format!("Enumerate displays: {e}"))?;
    let mut sources: Vec<_> = monitors
        .iter()
        .enumerate()
        .map(|(index, screen)| {
            let display = screen.display_info;
            CaptureSource {
                id: format!("monitor:{}", display.id),
                name: format!(
                    "Display {}{}",
                    index + 1,
                    if display.is_primary { " (primary)" } else { "" }
                ),
                kind: SourceKind::Monitor,
                width: display.width,
                height: display.height,
            }
        })
        .collect();
    #[cfg(windows)]
    sources.extend(native_windows::enumerate()?);
    Ok(sources)
}

pub fn enumerate_cameras() -> Result<Vec<CaptureSource>, String> {
    #[cfg(windows)]
    {
        nokhwa::query(nokhwa::utils::ApiBackend::MediaFoundation)
            .map(|cameras| {
                cameras
                    .into_iter()
                    .map(|camera| CaptureSource {
                        id: format!("camera:{}", camera.index()),
                        name: camera.human_name(),
                        kind: SourceKind::Camera,
                        width: 0,
                        height: 0,
                    })
                    .collect()
            })
            .map_err(|e| format!("Enumerate cameras: {e}"))
    }
    #[cfg(not(windows))]
    {
        Ok(Vec::new())
    }
}

#[cfg(feature = "native-rtc")]
pub struct RawCaptureFrame {
    #[cfg(windows)]
    pub(crate) gpu: Option<crate::graphics_capture::GpuFrame>,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub timestamp_us: i64,
}

pub(crate) enum FrameInput {
    Cpu(DynamicImage),
    #[cfg(all(windows, feature = "native-rtc"))]
    Shared(RawCaptureFrame),
}

impl From<DynamicImage> for FrameInput {
    fn from(image: DynamicImage) -> Self {
        Self::Cpu(image)
    }
}

#[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
enum FrameSink {
    #[cfg_attr(not(test), allow(dead_code))]
    Jpeg(SyncSender<CaptureFrame>),
    #[cfg(feature = "native-rtc")]
    Raw(SyncSender<RawCaptureFrame>),
}
#[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
enum CapturedFrame {
    Jpeg(CaptureFrame),
    #[cfg(feature = "native-rtc")]
    Raw(RawCaptureFrame),
}
#[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
impl FrameSink {
    fn encode(
        &self,
        kind: &str,
        generation: u64,
        image: DynamicImage,
        options: CaptureOptions,
        timestamp_us: i64,
    ) -> Result<CapturedFrame, String> {
        #[cfg(not(feature = "native-rtc"))]
        let _ = timestamp_us;
        match self {
            Self::Jpeg(_) => jpeg_frame(kind, generation, image, options).map(CapturedFrame::Jpeg),
            #[cfg(feature = "native-rtc")]
            Self::Raw(_) => {
                // The RTC pump scales in libyuv to the quality (and adaptive)
                // bound; only frames past the 4K ceiling are resized here.
                let (w, h) = options.quality.dimensions();
                let image = if image.width() > 0
                    && image.height() > 0
                    && !valid_video_dimensions(image.width(), image.height())
                {
                    // An area average: a 5120×1440 display has to keep its frame rate.
                    image.thumbnail(w, h)
                } else {
                    image
                };
                if !valid_video_dimensions(image.width(), image.height()) {
                    return Err("Raw video dimensions exceed the configured bound".into());
                }
                let rgba = image.into_rgba8();
                Ok(CapturedFrame::Raw(RawCaptureFrame {
                    #[cfg(windows)]
                    gpu: None,
                    width: rgba.width(),
                    height: rgba.height(),
                    rgba: rgba.into_raw(),
                    timestamp_us,
                }))
            }
        }
    }
    fn send(&self, frame: CapturedFrame) -> Result<(), mpsc::TrySendError<()>> {
        fn erased<T>(
            result: Result<(), mpsc::TrySendError<T>>,
        ) -> Result<(), mpsc::TrySendError<()>> {
            result.map_err(|e| match e {
                mpsc::TrySendError::Full(_) => mpsc::TrySendError::Full(()),
                mpsc::TrySendError::Disconnected(_) => mpsc::TrySendError::Disconnected(()),
            })
        }
        match (self, frame) {
            (Self::Jpeg(tx), CapturedFrame::Jpeg(frame)) => erased(tx.try_send(frame)),
            #[cfg(feature = "native-rtc")]
            (Self::Raw(tx), CapturedFrame::Raw(frame)) => erased(tx.try_send(frame)),
            #[cfg(feature = "native-rtc")]
            _ => Err(mpsc::TrySendError::Disconnected(())),
        }
    }
}
#[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
impl CapturedFrame {
    fn dimensions(&self) -> (u32, u32) {
        match self {
            Self::Jpeg(f) => (f.width, f.height),
            #[cfg(feature = "native-rtc")]
            Self::Raw(f) => (f.width, f.height),
        }
    }
}

pub struct CaptureSession {
    stop: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    errors: Arc<Mutex<Option<String>>>,
    diagnostics: Arc<Mutex<CaptureDiagnostics>>,
}

#[cfg(all(test, feature = "native-rtc"))]
pub(crate) fn fixture_epoch() -> &'static std::time::Instant {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now)
}

impl CaptureSession {
    #[cfg(all(test, feature = "native-rtc"))]
    pub(crate) fn synthetic_raw(
        tx: SyncSender<RawCaptureFrame>,
        generation: u64,
        options: CaptureOptions,
    ) -> Result<Self, String> {
        let (width, height) = options.quality.dimensions();
        Self::start(
            FrameSink::Raw(tx),
            "screen",
            generation,
            options,
            "Owned generated fixture".into(),
            move |_stop| {
                let mut index = 0_u8;
                Ok((
                    move || {
                        index = index.wrapping_add(1);
                        let mut image = image::RgbaImage::from_pixel(
                            width, height, image::Rgba([190, index, 35, 255]),
                        );
                        if matches!(options.codec, VideoCodecPreference::Hardware) {
                            // Only the generated fixture. Carry the monotonic capture
                            // time through H.264 in 16 cells plus their complements.
                            let stamp = fixture_epoch().elapsed().as_millis() as u16;
                            for cell in 0..32 {
                                let on = (stamp & (1 << (cell % 16)) != 0) ^ (cell >= 16);
                                let v = if on { 235 } else { 20 };
                                for y in height / 2 - 12..height / 2 + 12 {
                                    for x in cell * width / 32..(cell + 1) * width / 32 {
                                        image.put_pixel(x, y, image::Rgba([v, v, v, 255]));
                                    }
                                }
                            }
                        }
                        Ok(DynamicImage::ImageRgba8(image))
                    },
                    "Generated RGBA, no device".into(),
                ))
            },
        )
    }
    /// A detailed picture that needs real bitrate. `moving` scrolls and changes
    /// it every frame, like a game, or when `busy` a small part of it and now and
    /// then all; otherwise nothing changes, and it is sent
    /// at the pace `QuietSource` gives a still screen. With `screen`, a picture is
    /// ready only when a screen of 60 Hz draws one, and two of them can wait.
    #[cfg(all(test, feature = "native-rtc"))]
    pub(crate) fn synthetic_page(
        tx: SyncSender<RawCaptureFrame>,
        generation: u64,
        options: CaptureOptions,
        moving: bool,
        busy: bool,
        screen: bool,
    ) -> Result<Self, String> {
        let (width, height) = options.quality.dimensions();
        Self::start(
            FrameSink::Raw(tx),
            "screen",
            generation,
            options,
            "Owned generated page".into(),
            move |stop| {
                let row = width as usize * 4;
                let bytes = row * height as usize;
                let mut seed = 0x2545_f491_u32;
                let mut page = Vec::with_capacity(bytes * 2);
                while page.len() < bytes * 2 {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    let shade = 80 + (seed >> 25) as u8;
                    // Runs of four pixels: detailed, but not pure noise.
                    page.extend_from_slice(&[shade, shade, shade, 255].repeat(4));
                }
                let mut index = 0_usize;
                let begun = std::time::Instant::now();
                let mut drawn = 0_u128;
                Ok((
                    move || {
                        if screen {
                            let now = || begun.elapsed().as_nanos() * 60 / 1_000_000_000;
                            drawn = (drawn + 1).max(now().saturating_sub(1));
                            while now() < drawn {
                                thread::sleep(QuietSource::POLL);
                            }
                        }
                        if !moving && index > 0 {
                            for _ in 0..50 {
                                if stop.load(Ordering::Acquire) {
                                    return Err("Capture cancelled".into());
                                }
                                thread::sleep(Duration::from_millis(10));
                            }
                        }
                        let scrolls = moving && (!busy || begun.elapsed().as_secs() % 40 >= 32);
                        let line = if scrolls { index * 37 % height as usize } else { 0 };
                        index += 1;
                        let mut pixels = page[line * row..line * row + bytes].to_vec();
                        if busy {
                            // Something small moves all the time.
                            for y in 40..height as usize / 4 {
                                let from = ((y + index * 5) % height as usize) * row;
                                pixels[y * row..y * row + row / 5].copy_from_slice(&page[from..from + row / 5]);
                            }
                        }
                        image::RgbaImage::from_raw(width, height, pixels)
                            .map(DynamicImage::ImageRgba8)
                            .ok_or("Invalid page".into())
                    },
                    "Generated page, no device".into(),
                ))
            },
        )
    }
    // Historical JPEG fixture path. Production publishes only protected RTC.
    #[cfg(test)]
    #[allow(dead_code)]
    pub fn start_screen_source(
        tx: SyncSender<CaptureFrame>,
        generation: u64,
        source: CaptureSource,
        options: CaptureOptions,
    ) -> Result<Self, String> {
        Self::start_screen_output(FrameSink::Jpeg(tx), generation, source, options, false)
    }
    #[cfg(feature = "native-rtc")]
    pub fn start_screen_raw(
        tx: SyncSender<RawCaptureFrame>,
        generation: u64,
        source: CaptureSource,
        options: CaptureOptions,
        direct: bool,
    ) -> Result<Self, String> {
        Self::start_screen_output(FrameSink::Raw(tx), generation, source, options, direct)
    }
    #[cfg(any(test, feature = "native-rtc"))]
    fn start_screen_output(
        tx: FrameSink,
        generation: u64,
        source: CaptureSource,
        options: CaptureOptions,
        direct: bool,
    ) -> Result<Self, String> {
        let name = source.name.clone();
        #[cfg(all(windows, feature = "native-rtc"))]
        if matches!(&tx, FrameSink::Raw(_)) {
            return Self::start(tx, "screen", generation, options, name, move |stop| {
                let mut capture = crate::graphics_capture::GraphicsCapture::open(&source, stop)?;
                Ok((
                    move || capture.next_input(direct),
                    "Windows.Graphics.Capture · D3D11".into(),
                ))
            });
        }
        match source.kind {
            SourceKind::Monitor => {
                Self::start(tx, "screen", generation, options, name, move |_stop| {
                    let monitor = screenshots::Screen::all()
                        .map_err(|e| format!("Enumerate displays: {e}"))?
                        .into_iter()
                        .find(|screen| format!("monitor:{}", screen.display_info.id) == source.id)
                        .ok_or("The selected display is no longer available")?;
                    let format = format!(
                        "{}×{} native display",
                        monitor.display_info.width, monitor.display_info.height
                    );
                    Ok((
                        move || {
                            monitor
                                .capture()
                                .map(DynamicImage::ImageRgba8)
                                .map_err(|e| format!("Display capture failed: {e}"))
                        },
                        format,
                    ))
                })
            }
            SourceKind::Window => {
                #[cfg(windows)]
                {
                    Self::start(tx, "screen", generation, options, name, move |_stop| {
                        let mut window = native_windows::WindowCapture::open(&source)?;
                        Ok((
                            move || window.capture(),
                            "Selected window · PrintWindow".into(),
                        ))
                    })
                }
                #[cfg(not(windows))]
                {
                    let _ = (tx, generation, source, options, name);
                    Err("Window capture requires this app's Windows build".into())
                }
            }
            SourceKind::Camera => Err("Select a display or window to share".into()),
        }
    }

    // Historical JPEG fixture path. Production publishes only protected RTC.
    #[cfg(test)]
    #[allow(dead_code)]
    pub fn start_camera_source(
        tx: SyncSender<CaptureFrame>,
        generation: u64,
        source: CaptureSource,
        options: CaptureOptions,
    ) -> Result<Self, String> {
        Self::start_camera_output(FrameSink::Jpeg(tx), generation, source, options)
    }
    #[cfg(feature = "native-rtc")]
    pub fn start_camera_raw(
        tx: SyncSender<RawCaptureFrame>,
        generation: u64,
        source: CaptureSource,
        options: CaptureOptions,
    ) -> Result<Self, String> {
        Self::start_camera_output(FrameSink::Raw(tx), generation, source, options)
    }
    #[cfg(any(test, feature = "native-rtc"))]
    fn start_camera_output(
        tx: FrameSink,
        generation: u64,
        source: CaptureSource,
        options: CaptureOptions,
    ) -> Result<Self, String> {
        if source.kind != SourceKind::Camera {
            return Err("Select a camera device".into());
        }
        #[cfg(windows)]
        {
            let name = source.name.clone();
            Self::start(tx, "camera", generation, options, name, move |stop| {
                use nokhwa::{
                    pixel_format::RgbFormat,
                    utils::{
                        ApiBackend, FrameFormat, RequestedFormat, RequestedFormatType,
                    },
                };
                let options = options.normalized();
                let cameras = nokhwa::query(ApiBackend::MediaFoundation)
                    .map_err(|e| format!("Enumerate cameras: {e}"))?;
                let info = cameras
                    .into_iter()
                    .find(|camera| format!("camera:{}", camera.index()) == source.id)
                    .ok_or("The selected camera is no longer available")?;
                let formats = [
                    FrameFormat::MJPEG,
                    FrameFormat::YUYV,
                    FrameFormat::NV12,
                    FrameFormat::RAWRGB,
                ];
                // nokhwa's Closest matches only the requested pixel format and
                // looks up frame rates at the requested size, not the closest
                // one; the preview's 854×480 exists on no camera, so it always
                // failed with "Failed to fulfill requested format". Open with
                // any readable mode, then choose the real mode below.
                let requests = [
                    RequestedFormat::with_formats(RequestedFormatType::None, &formats),
                    RequestedFormat::with_formats(RequestedFormatType::AbsoluteHighestFrameRate, &formats),
                    RequestedFormat::with_formats(RequestedFormatType::AbsoluteHighestResolution, &formats),
                ];
                let mut last_error = String::new();
                let mut opened = None;
                for request in requests {
                    if stop.load(Ordering::Acquire) {
                        return Err("Camera request cancelled".into());
                    }
                    match nokhwa::Camera::with_backend(info.index().clone(), request, ApiBackend::MediaFoundation) {
                        Ok(camera) => {
                            opened = Some(camera);
                            break;
                        }
                        Err(error) => {
                            last_error = error.to_string();
                            // Busy or blocked does not get better with another format.
                            if camera_problem(&last_error) != CameraProblem::Format {
                                break;
                            }
                        }
                    }
                }
                let mut camera = opened.ok_or_else(|| camera_error_message(&last_error))?;
                // The device's real modes, best first. A mode that is listed
                // but will not stream falls back to the next one.
                let plan = camera
                    .compatible_camera_formats()
                    .map(|available| camera_format_plan(&available, options))
                    .unwrap_or_default();
                let mut streaming = None;
                let mut stream_error = String::new();
                for mode in plan.iter().take(6) {
                    if stop.load(Ordering::Acquire) {
                        return Err("Camera request cancelled".into());
                    }
                    let supported = [mode.format()];
                    if camera
                        .set_camera_requset(RequestedFormat::with_formats(
                            RequestedFormatType::Exact(*mode),
                            &supported,
                        ))
                        .is_err()
                    {
                        continue;
                    }
                    match camera.open_stream() {
                        Ok(()) => {
                            streaming = Some(*mode);
                            break;
                        }
                        Err(error) => {
                            stream_error = error.to_string();
                            let _ = camera.stop_stream();
                            if camera_problem(&stream_error) != CameraProblem::Format {
                                return Err(camera_error_message(&stream_error));
                            }
                        }
                    }
                }
                if streaming.is_none() {
                    if stop.load(Ordering::Acquire) {
                        return Err("Camera request cancelled".into());
                    }
                    // The mode chosen while opening, when no listed mode started.
                    camera.open_stream().map_err(|error| {
                        let error = error.to_string();
                        camera_error_message(if stream_error.is_empty() { &error } else { &stream_error })
                    })?;
                }
                // nokhwa reports 1 fps after an exact mode change; the mode
                // that started is what the camera delivers.
                let actual = streaming.unwrap_or_else(|| camera.camera_format());
                let format = format!(
                    "{}×{} · {} fps · {}",
                    actual.width(),
                    actual.height(),
                    actual.frame_rate(),
                    actual.format()
                );
                if stop.load(Ordering::Acquire) {
                    return Err("Camera request cancelled".into());
                }
                Ok((
                    move || {
                        let buffer = camera.frame().map_err(|e| camera_read_error(&e.to_string()))?;
                        if buffer.source_frame_format() == FrameFormat::MJPEG {
                            let mut reader = image::io::Reader::with_format(
                                std::io::Cursor::new(buffer.buffer()),
                                image::ImageFormat::Jpeg,
                            );
                            let mut limits = image::io::Limits::default();
                            limits.max_image_width = Some(4096);
                            limits.max_image_height = Some(4096);
                            limits.max_alloc = Some(64 * 1024 * 1024);
                            reader.limits(limits);
                            reader
                                .decode()
                                .map_err(|e| format!("Decode camera MJPEG: {e}"))
                        } else {
                            let rgb = buffer
                                .decode_image::<RgbFormat>()
                                .map_err(|e| format!("Unsupported camera frame format: {e}"))?;
                            image::RgbImage::from_raw(rgb.width(), rgb.height(), rgb.into_raw())
                                .map(DynamicImage::ImageRgb8)
                                .ok_or("Invalid camera frame dimensions".into())
                        }
                    },
                    format,
                ))
            })
        }
        #[cfg(not(windows))]
        {
            let _ = (tx, generation, source, options);
            Err("Camera capture requires this app's Windows build".into())
        }
    }

    #[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
    fn start<F, G, I>(
        tx: FrameSink,
        kind: &'static str,
        generation: u64,
        options: CaptureOptions,
        source: String,
        setup: F,
    ) -> Result<Self, String>
    where
        F: FnOnce(Arc<AtomicBool>) -> Result<(G, String), String> + Send + 'static,
        G: FnMut() -> Result<I, String> + 'static,
        I: Into<FrameInput>,
    {
        let mut options = options.normalized();
        if matches!(&tx, FrameSink::Jpeg(_)) {
            options.fps = options.fps.min(30);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let errors = Arc::new(Mutex::new(None));
        let worker_errors = errors.clone();
        let diagnostics = Arc::new(Mutex::new(CaptureDiagnostics {
            target_fps: options.fps,
            source,
            ..Default::default()
        }));
        let worker_stats = diagnostics.clone();
        let ready = Arc::new(AtomicBool::new(false));
        let worker_ready = ready.clone();
        let worker = thread::Builder::new()
            .name(format!("relay-{kind}"))
            .spawn(move || {
                if worker_stop.load(Ordering::Acquire) {
                    return;
                }
                let (mut capture, format) = match setup(worker_stop.clone()) {
                    Ok(value) => value,
                    Err(error) => {
                        if !worker_stop.load(Ordering::Acquire) {
                            if let Ok(mut slot) = worker_errors.lock() {
                                *slot = Some(error);
                            }
                        }
                        return;
                    }
                };
                if worker_stop.load(Ordering::Acquire) {
                    return;
                }
                if let Ok(mut stats) = worker_stats.lock() {
                    stats.device_format = format;
                }
                let target_interval = Duration::from_secs_f64(1.0 / options.fps as f64);
                let capture_clock = Instant::now();
                let mut measured_since = Instant::now();
                let mut measured_frames = 0;
                let mut pace = Pace::new(Instant::now());
                while !worker_stop.load(Ordering::Acquire) {
                    let result = capture().and_then(|image| {
                        let encode_started = Instant::now();
                        let timestamp = capture_clock.elapsed().as_micros().min(i64::MAX as u128) as i64;
                        let frame = match image.into() {
                            FrameInput::Cpu(image) => tx.encode(kind, generation, image, options, timestamp)?,
                            #[cfg(all(windows, feature = "native-rtc"))]
                            FrameInput::Shared(mut frame) => {
                                frame.timestamp_us = timestamp;
                                CapturedFrame::Raw(frame)
                            }
                        };
                        Ok((frame, encode_started.elapsed()))
                    });
                    let mut congestion = false;
                    let mut work = Duration::ZERO;
                    match result {
                        Ok((frame, elapsed)) => {
                            work = elapsed;
                            if worker_stop.load(Ordering::Acquire) {
                                break;
                            }
                            worker_ready.store(true, Ordering::Release);
                            let (width, height) = frame.dimensions();
                            #[cfg(all(windows, feature = "native-rtc"))]
                            let gpu = matches!(&frame, CapturedFrame::Raw(raw) if raw.gpu.is_some());
                            match tx.send(frame) {
                                Ok(()) => {
                                    measured_frames += 1;
                                    if let Ok(mut stats) = worker_stats.lock() {
                                        stats.frames += 1;
                                        #[cfg(all(windows, feature = "native-rtc"))]
                                        if kind == "screen" && matches!(tx, FrameSink::Raw(_)) {
                                            let path = if gpu { "Windows.Graphics.Capture · D3D11 shared" }
                                                else { "Windows.Graphics.Capture · CPU staging" };
                                            if stats.device_format != path { stats.device_format = path.into(); }
                                        }
                                        stats.actual_width = width;
                                        stats.actual_height = height;
                                        stats.encode_ms = elapsed.as_secs_f32() * 1000.0;
                                    }
                                }
                                Err(mpsc::TrySendError::Full(_)) => {
                                    congestion = true;
                                    if let Ok(mut stats) = worker_stats.lock() {
                                        stats.dropped_frames += 1;
                                    }
                                }
                                Err(mpsc::TrySendError::Disconnected(_)) => break,
                            }
                        }
                        Err(error) => {
                            worker_ready.store(false, Ordering::Release);
                            if !worker_stop.load(Ordering::Acquire) {
                                if let Ok(mut slot) = worker_errors.lock() {
                                    *slot = Some(error);
                                }
                            }
                            break;
                        }
                    }
                    if measured_since.elapsed() >= Duration::from_secs(1) {
                        if let Ok(mut stats) = worker_stats.lock() {
                            stats.delivered_fps =
                                measured_frames as f32 / measured_since.elapsed().as_secs_f32();
                        }
                        measured_since = Instant::now();
                        measured_frames = 0;
                    }
                    // Pace to the requested ceiling. Expensive capture/encoding and a full network
                    // queue lower the actual rate; never accumulate frames or spin at full CPU.
                    // The CPU guard counts only the work on the frame: `capture()` also waits
                    // for Windows to hand over a new frame, and counting that wait as work
                    // added half a frame of sleep after every frame (60 fps fell to ~35).
                    let interval = if congestion {
                        target_interval * 2
                    } else {
                        target_interval
                    };
                    let now = Instant::now();
                    let until = pace.after(now, interval).max(now + work / 2);
                    while !worker_stop.load(Ordering::Acquire) {
                        let left = until.saturating_duration_since(Instant::now());
                        if left.is_zero() {
                            break;
                        }
                        thread::sleep(left.min(Duration::from_millis(2)));
                    }
                }
            })
            .map_err(|e| format!("Start {kind} worker: {e}"))?;
        Ok(Self {
            stop,
            ready,
            worker: Some(worker),
            errors,
            diagnostics,
        })
    }

    pub fn is_starting(&self) -> bool {
        !self.stop.load(Ordering::Acquire)
            && !self.ready.load(Ordering::Acquire)
            && self
                .worker
                .as_ref()
                .is_some_and(|worker| !worker.is_finished())
    }
    pub fn is_active(&self) -> bool {
        !self.stop.load(Ordering::Acquire)
            && self.ready.load(Ordering::Acquire)
            && self
                .worker
                .as_ref()
                .is_some_and(|worker| !worker.is_finished())
    }

    pub fn diagnostics(&self) -> CaptureDiagnostics {
        self.diagnostics
            .lock()
            .map(|stats| stats.clone())
            .unwrap_or_default()
    }
    pub fn take_error(&self) -> Option<String> {
        self.errors.lock().ok()?.take()
    }
    /// Stop publication immediately; join/release native handles on a background thread.
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Release);
        self.ready.store(false, Ordering::Release);
    }
    pub fn stop(&mut self) {
        self.cancel();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
impl Drop for CaptureSession {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
#[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
fn choose_camera_format(
    formats: &[nokhwa::utils::CameraFormat],
    options: CaptureOptions,
) -> Option<nokhwa::utils::CameraFormat> {
    use nokhwa::utils::FrameFormat;
    let (width, height) = options.quality.dimensions();
    formats
        .iter()
        .copied()
        .filter(|format| {
            format.width() > 0
                && format.height() > 0
                && format.width() <= 4096
                && format.height() <= 4096
                && format.frame_rate() > 0
                && matches!(
                    format.format(),
                    FrameFormat::MJPEG
                        | FrameFormat::YUYV
                        | FrameFormat::NV12
                        | FrameFormat::RAWRGB
                )
        })
        .min_by_key(|format| {
            (
                format.frame_rate().abs_diff(options.fps),
                format.width().abs_diff(width) as u64 + format.height().abs_diff(height) as u64,
                if format.format() == FrameFormat::MJPEG {
                    0
                } else {
                    1
                },
            )
        })
}

/// Every usable mode, best first: closest frame rate, then closest size, MJPEG
/// before uncompressed formats. `choose_camera_format` is the first of these.
#[cfg(windows)]
#[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
fn camera_format_plan(
    formats: &[nokhwa::utils::CameraFormat],
    options: CaptureOptions,
) -> Vec<nokhwa::utils::CameraFormat> {
    let mut remaining = formats.to_vec();
    let mut plan = Vec::new();
    while let Some(best) = choose_camera_format(&remaining, options) {
        plan.push(best);
        remaining.retain(|format| *format != best);
    }
    plan
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CameraProblem {
    /// Windows privacy settings block camera access for desktop apps.
    Blocked,
    /// Another app holds the camera.
    InUse,
    /// The camera was unplugged or disabled.
    Gone,
    /// Nothing matched this mode; another format may work.
    Format,
}

/// Classifies Media Foundation errors by their HRESULTs and messages.
pub(crate) fn camera_problem(raw: &str) -> CameraProblem {
    let text = raw.to_ascii_lowercase();
    let any = |needles: &[&str]| needles.iter().any(|needle| text.contains(needle));
    if any(&["0x80070005", "access is denied", "access denied", "e_accessdenied"]) {
        CameraProblem::Blocked
    } else if any(&[
        "0xc00d3704", // MF_E_HW_MFT_FAILED_START_STREAMING
        "0xc00d3ea3", // MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED
        "0x800700aa", // ERROR_BUSY
        "lack of hardware resources",
        "preempted",
        "in use",
        "being used",
    ]) {
        CameraProblem::InUse
    } else if any(&[
        "0xc00d3ea2", // MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED
        "0x80070491",
        "0x8007048f", // ERROR_DEVICE_NOT_CONNECTED
        "no longer available",
        "invalidated",
        "not connected",
    ]) {
        CameraProblem::Gone
    } else {
        CameraProblem::Format
    }
}

/// What the person can do about a camera that will not open.
pub(crate) fn camera_error_message(raw: &str) -> String {
    match camera_problem(raw) {
        CameraProblem::Blocked => "Windows is blocking camera access. Open Windows Settings › Privacy & security › Camera, turn on \"Let desktop apps access your camera\", then try again.".into(),
        CameraProblem::InUse => "Another app is using this camera. Close it there (for example Teams, Zoom, OBS or a browser tab), then try again.".into(),
        CameraProblem::Gone => "The camera was unplugged or turned off. Plug it back in or choose another camera.".into(),
        CameraProblem::Format if raw.to_ascii_lowercase().contains("fulfill") => "This camera offers no picture format Relay can read. Try another camera or update its driver.".into(),
        CameraProblem::Format => format!("The camera did not start ({raw}). Try again, or choose another camera."),
    }
}

/// The same for a camera that opened and then gives no picture. Windows often
/// says only at the first picture that another app has the camera.
#[cfg_attr(not(any(test, windows)), allow(dead_code))]
fn camera_read_error(raw: &str) -> String {
    match camera_problem(raw) {
        CameraProblem::Format => format!("The camera sends no picture ({raw}). Try again, or choose another camera."),
        _ => camera_error_message(raw),
    }
}

/// Keeps the person's camera across a refreshed list, whose ids follow the
/// device order: the same name wins over the same position. With nothing
/// chosen yet, the first camera is chosen, as Discord does.
pub(crate) fn follow_camera_selection(
    selected: &mut Option<String>,
    before: &[CaptureSource],
    after: &[CaptureSource],
) {
    let name = selected
        .as_ref()
        .and_then(|id| before.iter().find(|source| &source.id == id))
        .map(|source| source.name.clone());
    *selected = match name {
        Some(name) => after
            .iter()
            .find(|source| source.name == name)
            .map(|source| source.id.clone()),
        None => selected
            .as_ref()
            .filter(|id| after.iter().any(|source| &source.id == *id))
            .cloned(),
    }
    .or_else(|| after.first().map(|source| source.id.clone()));
}

#[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
fn jpeg_frame(
    kind: &str,
    generation: u64,
    image: DynamicImage,
    options: CaptureOptions,
) -> Result<CaptureFrame, String> {
    let options = options.normalized();
    let (width, height) = options.quality.dimensions();
    let mut rgb = if image.width() > width || image.height() > height {
        image.resize(width, height, FilterType::Triangle).to_rgb8()
    } else {
        image.to_rgb8()
    };
    for _ in 0..4 {
        let mut quality = options.jpeg_quality;
        loop {
            let mut jpeg = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, quality)
                .encode(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    image::ColorType::Rgb8,
                )
                .map_err(|e| format!("Encode shared frame: {e}"))?;
            if jpeg.len() <= MAX_FRAME_BYTES {
                return Ok(CaptureFrame {
                    kind: kind.into(),
                    generation,
                    jpeg,
                    width: rgb.width(),
                    height: rgb.height(),
                });
            }
            if quality <= 20 {
                break;
            }
            quality = ((u16::from(quality) * 3 / 4) as u8).max(20);
        }
        rgb = image::imageops::resize(
            &rgb,
            (rgb.width() * 3 / 4).max(1),
            (rgb.height() * 3 / 4).max(1),
            FilterType::Triangle,
        );
    }
    Err("This frame still exceeds the sharing limit. Choose a lower quality profile.".into())
}

#[cfg(windows)]
mod native_windows {
    use super::*;
    use windows::Win32::{
        Foundation::{BOOL, HWND, LPARAM, RECT},
        Graphics::{
            Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
            Gdi::*,
        },
        Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS},
        UI::WindowsAndMessaging::*,
    };

    unsafe fn owner_process(hwnd: HWND) -> Option<u32> {
        let mut process_id = 0;
        if GetWindowThreadProcessId(hwnd, Some(&mut process_id)) == 0 || process_id == 0 {
            None
        } else {
            Some(process_id)
        }
    }

    pub(super) fn enumerate() -> Result<Vec<CaptureSource>, String> {
        unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
            // The shell window is the desktop itself ("Program Manager").
            if !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
                || hwnd == GetShellWindow()
            {
                return BOOL(1);
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4)
                .is_ok()
                && cloaked != 0
            {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }
            let mut text = vec![0u16; (len as usize).min(512) + 1];
            let used = GetWindowTextW(hwnd, &mut text);
            let mut rect = RECT::default();
            if used == 0
                || GetWindowRect(hwnd, &mut rect).is_err()
                || rect.right <= rect.left
                || rect.bottom <= rect.top
            {
                return BOOL(1);
            }
            let Some(process_id) = owner_process(hwnd) else {
                return BOOL(1);
            };
            let sources = &mut *(data.0 as *mut Vec<CaptureSource>);
            sources.push(CaptureSource {
                id: format!("window:{:x}:{process_id}", hwnd.0 as usize),
                name: String::from_utf16_lossy(&text[..used as usize]),
                kind: SourceKind::Window,
                width: (rect.right - rect.left) as u32,
                height: (rect.bottom - rect.top) as u32,
            });
            BOOL(1)
        }
        let mut sources: Vec<CaptureSource> = Vec::new();
        unsafe {
            EnumWindows(
                Some(visit),
                LPARAM((&mut sources as *mut Vec<CaptureSource>) as isize),
            )
            .map_err(|e| format!("Enumerate windows: {e}"))?;
        }
        sources.sort_by_key(|a| a.name.to_lowercase());
        Ok(sources)
    }

    #[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
    struct Surface {
        dc: HDC,
        bitmap: HBITMAP,
        previous: HGDIOBJ,
        width: i32,
        height: i32,
    }
    #[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
    impl Surface {
        unsafe fn new(source: HDC, width: i32, height: i32) -> Result<Self, String> {
            let dc = CreateCompatibleDC(source);
            if dc.is_invalid() {
                return Err("Cannot create window capture context".into());
            }
            let bitmap = CreateCompatibleBitmap(source, width, height);
            if bitmap.is_invalid() {
                let _ = DeleteDC(dc);
                return Err("Cannot allocate window capture bitmap".into());
            }
            let previous = SelectObject(dc, bitmap);
            Ok(Self {
                dc,
                bitmap,
                previous,
                width,
                height,
            })
        }
    }
    impl Drop for Surface {
        fn drop(&mut self) {
            unsafe {
                SelectObject(self.dc, self.previous);
                let _ = DeleteObject(self.bitmap);
                let _ = DeleteDC(self.dc);
            }
        }
    }
    #[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
    pub(super) struct WindowCapture {
        hwnd: HWND,
        process_id: u32,
        surface: Option<Surface>,
    }
    #[cfg_attr(not(any(test, feature = "native-rtc")), allow(dead_code))]
    impl WindowCapture {
        pub(super) fn open(source: &CaptureSource) -> Result<Self, String> {
            if !enumerate()?.iter().any(|window| window.id == source.id) {
                return Err("The selected window is closed, replaced, hidden or minimized".into());
            }
            let (handle, owner) = source
                .id
                .strip_prefix("window:")
                .and_then(|value| value.split_once(':'))
                .ok_or("Invalid window source")?;
            let raw = usize::from_str_radix(handle, 16).map_err(|_| "Invalid window source")?;
            let process_id = owner.parse::<u32>().map_err(|_| "Invalid window owner")?;
            let hwnd = HWND(raw as *mut std::ffi::c_void);
            if !unsafe { IsWindow(hwnd).as_bool() && owner_process(hwnd) == Some(process_id) } {
                return Err("The selected window was closed or replaced. Choose it again.".into());
            }
            Ok(Self {
                hwnd,
                process_id,
                surface: None,
            })
        }
        pub(super) fn capture(&mut self) -> Result<DynamicImage, String> {
            unsafe {
                if !IsWindow(self.hwnd).as_bool()
                    || owner_process(self.hwnd) != Some(self.process_id)
                    || !IsWindowVisible(self.hwnd).as_bool()
                    || IsIconic(self.hwnd).as_bool()
                {
                    return Err("The shared window is closed, replaced, hidden or minimized. Restore it or choose another source.".into());
                }
                let mut affinity = 0u32;
                if GetWindowDisplayAffinity(self.hwnd, &mut affinity).is_ok() && affinity != 0 {
                    return Err("This window prevents screen capture".into());
                }
                let mut rect = RECT::default();
                GetWindowRect(self.hwnd, &mut rect)
                    .map_err(|e| format!("Read window dimensions: {e}"))?;
                let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
                if width <= 0
                    || height <= 0
                    || width > 8192
                    || height > 8192
                    || i64::from(width) * i64::from(height) > 32_000_000
                {
                    return Err("The selected window has unsupported capture dimensions".into());
                }
                if self
                    .surface
                    .as_ref()
                    .is_none_or(|surface| surface.width != width || surface.height != height)
                {
                    let source_dc = GetWindowDC(self.hwnd);
                    if source_dc.is_invalid() {
                        return Err("Cannot access the selected window".into());
                    }
                    let surface = Surface::new(source_dc, width, height);
                    ReleaseDC(self.hwnd, source_dc);
                    self.surface = Some(surface?);
                }
                let surface = self.surface.as_ref().unwrap();
                let mut pixels = vec![0u8; width as usize * height as usize * 4];
                let mut info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: width,
                        biHeight: -height,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                // The compositor flag supports modern windows; classic WM_PRINT
                // renderers can require the plain flag. Both target this HWND only.
                for flags in [PW_RENDERFULLCONTENT, 0] {
                    if owner_process(self.hwnd) != Some(self.process_id) {
                        return Err(
                            "The shared window was closed or replaced. Choose another source."
                                .into(),
                        );
                    }
                    if !PrintWindow(self.hwnd, surface.dc, PRINT_WINDOW_FLAGS(flags)).as_bool() {
                        continue;
                    }
                    SelectObject(surface.dc, surface.previous);
                    let lines = GetDIBits(
                        surface.dc,
                        surface.bitmap,
                        0,
                        height as u32,
                        Some(pixels.as_mut_ptr().cast()),
                        &mut info,
                        DIB_RGB_COLORS,
                    );
                    SelectObject(surface.dc, surface.bitmap);
                    // A recycled HWND must not publish pixels from a replacement app.
                    if owner_process(self.hwnd) != Some(self.process_id) {
                        return Err(
                            "The shared window was closed or replaced. Choose another source."
                                .into(),
                        );
                    }
                    if lines != height {
                        return Err("Cannot read the selected window's frame".into());
                    }
                    if pixels.chunks_exact(4).all(|pixel| pixel[..3] == [0, 0, 0]) {
                        continue;
                    }
                    for pixel in pixels.chunks_exact_mut(4) {
                        pixel.swap(0, 2);
                        pixel[3] = 255;
                    }
                    return image::RgbaImage::from_raw(width as u32, height as u32, pixels)
                        .map(DynamicImage::ImageRgba8)
                        .ok_or("Invalid window frame dimensions".into());
                }
                Err("This window returned a blank or unsupported capture frame. Protected or GPU-rendered apps may require display sharing.".into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quality_profiles_bound_dimensions_and_preserve_aspect_ratio() {
        for (quality, dimensions) in [
            (CaptureQuality::P480, (853, 480)),
            (CaptureQuality::P720, (1280, 720)),
            (CaptureQuality::P1080, (1920, 1080)),
            (CaptureQuality::P1440, (2560, 1440)),
            (CaptureQuality::P2160, (3840, 2160)),
            (CaptureQuality::Source, (3840, 2160)),
        ] {
            let frame = jpeg_frame(
                "screen",
                42,
                DynamicImage::new_rgb8(3840, 2160),
                CaptureOptions {
                    quality,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!((frame.width, frame.height), dimensions);
            assert_eq!(frame.generation, 42);
            assert!(frame.jpeg.len() <= MAX_FRAME_BYTES);
            assert!(image::load_from_memory(&frame.jpeg).is_ok());
        }
    }
    #[test]
    fn options_clamp_frame_rate_and_image_quality() {
        let options = CaptureOptions {
            fps: 120,
            jpeg_quality: 255,
            ..Default::default()
        }
        .normalized();
        assert_eq!((options.fps, options.jpeg_quality), (60, 90));
        assert_eq!(
            CaptureOptions {
                fps: 0,
                jpeg_quality: 0,
                ..Default::default()
            }
            .normalized()
            .fps,
            15
        );
        for fps in [15, 24, 30, 60] {
            assert_eq!(
                CaptureOptions {
                    fps,
                    ..Default::default()
                }
                .normalized()
                .fps,
                fps
            );
        }
    }

    #[test]
    fn old_capture_preferences_default_to_automatic_bitrate_and_new_choices_round_trip() {
        let old: CaptureOptions =
            serde_json::from_str(r#"{"quality":"P1080","fps":30,"jpeg_quality":70}"#).unwrap();
        assert_eq!(old.bitrate, VideoBitrate::Auto);
        assert!(old.adaptive_video);
        let explicit: CaptureOptions=serde_json::from_str(r#"{"quality":"P720","fps":30,"jpeg_quality":70,"adaptive_video":false}"#).unwrap();
        assert!(!explicit.adaptive_video);
        for quality in [
            CaptureQuality::P1440,
            CaptureQuality::P2160,
            CaptureQuality::Source,
        ] {
            let options = CaptureOptions {
                quality,
                fps: 24,
                bitrate: VideoBitrate::Mbps20,
                ..Default::default()
            };
            assert_eq!(
                serde_json::from_str::<CaptureOptions>(&serde_json::to_string(&options).unwrap())
                    .unwrap(),
                options
            );
        }
    }

    #[test]
    fn bandwidth_presets_preserve_audio_codec_and_priority_and_roundtrip() {
        for preset in [BandwidthPreset::Automatic, BandwidthPreset::Balanced, BandwidthPreset::Saver] {
            let mut options=CaptureOptions { application_audio: true, codec: VideoCodecPreference::Software,
                priority: VideoPriority::Motion, adaptive_video: false, ..Default::default() };
            preset.apply(&mut options);
            assert!(preset.matches(options));
            assert!(options.application_audio);
            assert_eq!(options.codec, VideoCodecPreference::Software);
            assert_eq!(options.priority, VideoPriority::Motion);
            assert_eq!(serde_json::from_str::<CaptureOptions>(&serde_json::to_string(&options).unwrap()).unwrap(),options);
            assert!(options.adaptive_video);
            if preset==BandwidthPreset::Saver { assert_eq!(options.target_bitrate(),1_000_000); }
            options.adaptive_video=false;
            assert!(!preset.matches(options));
        }
    }

    #[test]
    fn bitrate_tracks_actual_resolution_and_frame_rate_with_a_manual_ceiling() {
        for (quality, expected) in [
            (CaptureQuality::P480, 800_000),
            (CaptureQuality::P720, 4_000_000),
            (CaptureQuality::P1080, 4_000_000),
            (CaptureQuality::P1440, 8_000_000),
            (CaptureQuality::P2160, 16_000_000),
        ] {
            assert_eq!(
                CaptureOptions {
                    quality,
                    ..Default::default()
                }
                .target_bitrate(),
                expected
            );
        }
        let source = CaptureOptions {
            quality: CaptureQuality::Source,
            fps: 60,
            ..Default::default()
        };
        assert_eq!(source.target_bitrate(), 32_000_000);
        assert_eq!(source.target_bitrate_for(1280, 720, 30), 4_000_000);
        assert_eq!(source.target_bitrate_for(2560, 1440, 24), 6_400_000);
        assert_eq!(
            source.target_bitrate_for(u32::MAX, u32::MAX, u32::MAX),
            32_000_000
        );
        for (bitrate, expected) in [
            (VideoBitrate::Mbps1, 1_000_000),
            (VideoBitrate::Mbps2, 2_000_000),
            (VideoBitrate::Mbps4, 4_000_000),
            (VideoBitrate::Mbps8, 8_000_000),
            (VideoBitrate::Mbps12, 12_000_000),
            (VideoBitrate::Mbps20, 20_000_000),
            (VideoBitrate::Mbps32, 32_000_000),
        ] {
            assert_eq!(
                CaptureOptions { bitrate, ..source }.target_bitrate_for(3840, 2160, 60),
                expected
            );
        }
    }

    #[test]
    fn video_dimensions_reject_oversized_or_empty_untrusted_frames() {
        assert!(valid_video_dimensions(3840, 2160));
        assert!(valid_video_dimensions(2160, 2160));
        assert!(!valid_video_dimensions(0, 2160));
        assert!(!valid_video_dimensions(3840, 0));
        assert!(!valid_video_dimensions(3841, 2160));
        assert!(!valid_video_dimensions(3840, 2161));
        assert!(!valid_video_dimensions(u32::MAX, u32::MAX));
    }

    #[cfg(feature = "native-rtc")]
    #[test]
    fn raw_source_preserves_pixels_without_upscaling_and_fits_portrait_to_the_ceiling() {
        let (tx, _rx) = mpsc::sync_channel(1);
        let sink = FrameSink::Raw(tx);
        let options = CaptureOptions {
            quality: CaptureQuality::Source,
            ..Default::default()
        };
        let CapturedFrame::Raw(frame) = sink
            .encode("screen", 1, DynamicImage::new_rgba8(640, 480), options, 10)
            .unwrap()
        else {
            panic!("Expected a raw frame")
        };
        assert_eq!(
            (frame.width, frame.height, frame.timestamp_us),
            (640, 480, 10)
        );
        assert_eq!(frame.rgba.len(), 640 * 480 * 4);
        let CapturedFrame::Raw(frame) = sink
            .encode(
                "screen",
                1,
                DynamicImage::new_rgba8(2160, 3840),
                options,
                20,
            )
            .unwrap()
        else {
            panic!("Expected a raw frame")
        };
        assert_eq!((frame.width, frame.height), (1215, 2160));
        assert!(valid_video_dimensions(frame.width, frame.height));
        let CapturedFrame::Raw(frame) = sink
            .encode(
                "screen",
                1,
                DynamicImage::new_rgba8(3840, 2160),
                options,
                30,
            )
            .unwrap()
        else {
            panic!("Expected a raw frame")
        };
        assert_eq!((frame.width, frame.height), (3840, 2160));
        assert_eq!(frame.rgba.len() as u64, MAX_VIDEO_PIXELS * 4);
        assert!(sink
            .encode("screen", 1, DynamicImage::new_rgba8(0, 1), options, 40)
            .is_err());
    }

    #[test]
    fn noisy_high_quality_frames_are_adapted_to_the_transport_limit() {
        let mut seed = 0x1234_5678u32;
        let pixels = (0..1280 * 720 * 3)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as u8
            })
            .collect();
        let image = DynamicImage::ImageRgb8(image::RgbImage::from_raw(1280, 720, pixels).unwrap());
        let frame = jpeg_frame(
            "camera",
            7,
            image,
            CaptureOptions {
                jpeg_quality: 90,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(frame.jpeg.len() <= MAX_FRAME_BYTES);
        assert!(frame.width <= 1280 && frame.height <= 720);
        let decoded = image::load_from_memory(&frame.jpeg).unwrap();
        assert_eq!(
            (decoded.width(), decoded.height()),
            (frame.width, frame.height)
        );
    }

    #[test]
    fn full_outgoing_queue_drops_frames_instead_of_blocking_capture() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut session = CaptureSession::start(
            FrameSink::Jpeg(tx),
            "screen",
            17,
            CaptureOptions::default(),
            "Synthetic test".into(),
            |_stop| Ok((|| Ok(DynamicImage::new_rgb8(1, 1)), "Test frames".into())),
        )
        .unwrap();
        thread::sleep(Duration::from_millis(250));
        session.cancel();
        session.stop();
        let diagnostics = session.diagnostics();
        assert_eq!(diagnostics.frames, 1);
        assert!(diagnostics.dropped_frames > 0);
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(1)).unwrap().generation,
            17
        );
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn cancel_during_capture_prevents_late_publication_without_devices() {
        let (tx, rx) = mpsc::sync_channel(2);
        let (entered_tx, entered_rx) = mpsc::sync_channel(1);
        let (resume_tx, resume_rx) = mpsc::sync_channel(1);
        let mut session = CaptureSession::start(
            FrameSink::Jpeg(tx),
            "screen",
            99,
            CaptureOptions::default(),
            "Synthetic test".into(),
            move |_stop| {
                let mut first = true;
                Ok((
                    move || {
                        if first {
                            first = false;
                        } else {
                            let _ = entered_tx.send(());
                            let _ = resume_rx.recv_timeout(Duration::from_secs(2));
                        }
                        Ok(DynamicImage::new_rgb8(1, 1))
                    },
                    "Test frames".into(),
                ))
            },
        )
        .unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(1)).unwrap().generation,
            99
        );
        entered_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        session.cancel();
        resume_tx.send(()).unwrap();
        session.stop();
        assert!(rx.try_recv().is_err());
        assert!(session.worker.is_none());
    }
    #[cfg(windows)]
    #[test]
    fn a_camera_without_mjpeg_opens_in_its_own_format_with_fallbacks() {
        use nokhwa::utils::{CameraFormat, FrameFormat};
        // Many webcams and virtual cameras offer only NV12 or YUY2.
        let modes = [
            CameraFormat::new_from(1920, 1080, FrameFormat::NV12, 30),
            CameraFormat::new_from(1280, 720, FrameFormat::NV12, 30),
            CameraFormat::new_from(640, 480, FrameFormat::YUYV, 30),
            CameraFormat::new_from(1280, 720, FrameFormat::GRAY, 30),
        ];
        let plan = camera_format_plan(&modes, CaptureOptions::default());
        assert_eq!(plan.len(), 3, "an unreadable format is never tried: {plan:?}");
        assert_eq!(plan[0], modes[1], "the requested size first");
        assert!(plan.contains(&modes[0]) && plan.contains(&modes[2]), "the others are fallbacks");
        assert!(camera_format_plan(&modes[3..], CaptureOptions::default()).is_empty());
    }

    #[cfg(all(windows, feature = "native-rtc"))]
    #[test]
    #[ignore = "opens the first real camera on this PC"]
    fn the_first_real_camera_previews_at_the_size_no_camera_offers() {
        let source = enumerate_cameras().unwrap().into_iter().next().expect("a camera");
        let (tx, frames) = std::sync::mpsc::sync_channel(1);
        let options = CaptureOptions {
            quality: CaptureQuality::P480,
            fps: 15,
            application_audio: false,
            ..Default::default()
        };
        let session = CaptureSession::start_camera_raw(tx, 0, source.clone(), options).unwrap();
        let frame = frames.recv_timeout(std::time::Duration::from_secs(15));
        let error = session.take_error();
        println!("Camera {}: frame {:?}, error {error:?}, mode {:?}", source.name, frame.as_ref().map(|f| (f.width, f.height)), session.diagnostics().device_format);
        assert!(error.is_none() && frame.is_ok());
    }

    #[test]
    fn camera_errors_say_what_the_person_can_do() {
        let blocked = "Could not initialize MediaFoundation: Failed to open: Access is denied. (0x80070005)";
        assert_eq!(camera_problem(blocked), CameraProblem::Blocked);
        assert!(camera_error_message(blocked).contains("Privacy & security › Camera"));
        let busy = "Failed to open stream: Hardware MFT failed to start streaming due to lack of hardware resources. (0xC00D3704)";
        assert_eq!(camera_problem(busy), CameraProblem::InUse);
        assert!(camera_error_message(busy).contains("Another app is using this camera"));
        assert_eq!(camera_problem("The video recording device is preempted by another immersive application. (0xC00D3EA3)"), CameraProblem::InUse);
        assert_eq!(camera_problem("The video recording device is no longer present. (0xC00D3EA2)"), CameraProblem::Gone);
        let format = "Could not initialize MediaFoundation: Failed to fulfill requested format";
        assert_eq!(camera_problem(format), CameraProblem::Format);
        assert!(camera_error_message(format).contains("no picture format"));
        // OBS had the camera: it opened, and the first picture failed.
        let taken = "Could not capture frame: Hardware MFT failed to start streaming due to lack of hardware resources. (0xC00D3704)";
        assert_eq!(camera_read_error(taken), camera_error_message(busy));
        assert!(camera_read_error("Could not capture frame: Unspecified error (0x80004005)").contains("0x80004005"));
    }

    #[test]
    fn the_chosen_camera_follows_its_name_when_the_list_changes() {
        let camera = |index: usize, name: &str| CaptureSource {
            id: format!("camera:{index}"),
            name: name.into(),
            kind: SourceKind::Camera,
            width: 0,
            height: 0,
        };
        let before = [camera(0, "Laptop"), camera(1, "Logitech C920")];
        // A new camera plugged in first shifts the indices.
        let after = [camera(0, "Elgato"), camera(1, "Laptop"), camera(2, "Logitech C920")];
        let mut selected = Some("camera:1".to_owned());
        follow_camera_selection(&mut selected, &before, &after);
        assert_eq!(selected.as_deref(), Some("camera:2"), "still the Logitech");
        // The chosen camera unplugged: the first one, like Windows' default.
        let unplugged = [camera(0, "Elgato"), camera(1, "Laptop")];
        follow_camera_selection(&mut selected, &after, &unplugged);
        assert_eq!(selected.as_deref(), Some("camera:0"));
        let mut none = None;
        follow_camera_selection(&mut none, &[], &unplugged);
        assert_eq!(none.as_deref(), Some("camera:0"), "a first camera is chosen");
        follow_camera_selection(&mut none, &unplugged, &[]);
        assert_eq!(none, None);
    }

    #[cfg(windows)]
    #[test]
    fn camera_mode_selection_uses_real_formats_and_requested_fps() {
        use nokhwa::utils::{CameraFormat, FrameFormat};
        let modes = [
            CameraFormat::new_from(1280, 720, FrameFormat::MJPEG, 15),
            CameraFormat::new_from(640, 480, FrameFormat::YUYV, 30),
            CameraFormat::new_from(1280, 720, FrameFormat::MJPEG, 30),
        ];
        assert_eq!(
            choose_camera_format(&modes, CaptureOptions::default()),
            Some(modes[2])
        );
        assert_eq!(
            choose_camera_format(&modes[..2], CaptureOptions::default()),
            Some(modes[1])
        );
        assert_eq!(
            choose_camera_format(
                &modes,
                CaptureOptions {
                    fps: 15,
                    ..Default::default()
                }
            ),
            Some(modes[0])
        );
        // A device that only advertises 15 FPS must not be reported as a 30 FPS mode.
        assert_eq!(
            choose_camera_format(&modes[..1], CaptureOptions::default()),
            Some(modes[0])
        );
        assert!(choose_camera_format(&[], CaptureOptions::default()).is_none());
    }

    /// Shares scripts/test-copy/test-window.py, which must be open and draws with
    /// every picture of the screen. RELAY_TEST_WINDOW_DRAWS is the file with what
    /// it prints: how many it drew each second. Nothing else is captured.
    #[cfg(all(windows, feature = "native-rtc"))]
    #[test]
    #[ignore = "captures the open window of scripts/test-copy/test-window.py"]
    fn actual_test_window_is_captured_at_the_chosen_rate() {
        let source = native_windows::enumerate()
            .unwrap()
            .into_iter()
            .find(|source| source.name.contains("Relay testvindue"))
            .expect("open scripts/test-copy/test-window.py first");
        for fps in [60, 30] {
            let options = CaptureOptions { fps, ..Default::default() };
            let (sender, frames) = mpsc::sync_channel(1);
            let session =
                CaptureSession::start_screen_raw(sender, 1, source.clone(), options, true).unwrap();
            frames.recv_timeout(Duration::from_secs(10)).expect("a first picture");
            let (start, mut last) = (Instant::now(), Instant::now());
            let (mut pictures, mut longest) = (0, Duration::ZERO);
            while start.elapsed() < Duration::from_secs(8) {
                if frames.recv_timeout(Duration::from_millis(100)).is_ok() {
                    pictures += 1;
                    longest = longest.max(last.elapsed());
                    last = Instant::now();
                }
            }
            let rate = f64::from(pictures) / start.elapsed().as_secs_f64();
            println!(
                "measure capture: {fps} chosen, {rate:.1} captured, longest wait {} ms, {:?}, {:?}",
                longest.as_millis(), session.diagnostics(), session.take_error(),
            );
            // A machine without a graphics card draws fewer than 60 itself.
            let drawn = std::fs::read_to_string(std::env::var("RELAY_TEST_WINDOW_DRAWS").unwrap()).unwrap();
            let drawn: Vec<f64> = drawn.lines().rev().take(7).map(|line| line["draws ".len()..].trim().parse().unwrap()).collect();
            let drawn = drawn.iter().sum::<f64>() / drawn.len() as f64;
            println!("measure capture: the window drew {drawn:.1}");
            assert!(rate > drawn.min(f64::from(fps)) * 0.9, "{rate:.1} pictures a second of {fps}, {drawn:.1} drawn");
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "briefly creates a controlled native window; captures only that test window"]
    fn actual_native_window_capture_and_minimized_rejection() {
        use windows::{
            core::w,
            Win32::{
                Foundation::{HWND, LPARAM, LRESULT, WPARAM},
                Graphics::Gdi::{
                    BeginPaint, EndPaint, FillRect, GetStockObject, UpdateWindow, HBRUSH, HDC,
                    PAINTSTRUCT, WHITE_BRUSH,
                },
                UI::WindowsAndMessaging::*,
            },
        };
        unsafe extern "system" fn paint(
            hwnd: HWND,
            message: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            if message == WM_PRINT || message == WM_PRINTCLIENT || message == WM_PAINT {
                let mut rect = windows::Win32::Foundation::RECT::default();
                let mut paint = PAINTSTRUCT::default();
                let dc = if message == WM_PAINT {
                    BeginPaint(hwnd, &mut paint)
                } else {
                    HDC(wparam.0 as *mut std::ffi::c_void)
                };
                if GetClientRect(hwnd, &mut rect).is_ok() {
                    FillRect(dc, &rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));
                }
                if message == WM_PAINT {
                    let _ = EndPaint(hwnd, &paint);
                }
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        struct TestWindow(HWND);
        impl Drop for TestWindow {
            fn drop(&mut self) {
                unsafe {
                    let _ = DestroyWindow(self.0);
                }
            }
        }
        // A small white native window, painted before capture and closed on return.
        // No existing app, desktop, camera or microphone is captured by this test.
        unsafe {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(paint),
                lpszClassName: w!("RelayCaptureControlledWindow"),
                ..Default::default()
            });
        }
        let test = unsafe {
            TestWindow(
                CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    w!("RelayCaptureControlledWindow"),
                    w!("Relay controlled capture test"),
                    WS_POPUP | WS_VISIBLE,
                    0,
                    0,
                    320,
                    240,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap(),
            )
        };
        unsafe {
            let _ = UpdateWindow(test.0);
            let _ = windows::Win32::Graphics::Dwm::DwmFlush();
        }
        let source = native_windows::enumerate()
            .unwrap()
            .into_iter()
            .find(|source| {
                source.id == format!("window:{:x}:{}", test.0 .0 as usize, std::process::id())
            })
            .unwrap();
        let mut replaced = source.clone();
        replaced.id = format!(
            "window:{:x}:{}",
            test.0 .0 as usize,
            std::process::id().wrapping_add(1)
        );
        assert!(native_windows::WindowCapture::open(&replaced).is_err());
        let mut capture = native_windows::WindowCapture::open(&source).unwrap();
        let image = capture.capture().unwrap();
        assert_eq!((image.width(), image.height()), (320, 240));
        assert!(image
            .to_rgb8()
            .pixels()
            .any(|pixel| pixel.0 == [255, 255, 255]));
        #[cfg(feature = "native-rtc")]
        {
            let stop = Arc::new(AtomicBool::new(false));
            let mut graphics =
                crate::graphics_capture::GraphicsCapture::open(&source, stop.clone()).unwrap();
            let frame = graphics.capture().unwrap();
            assert!(frame.width() > 0 && frame.height() > 0);
            assert!(frame
                .to_rgb8()
                .pixels()
                .any(|pixel| pixel.0.iter().any(|c| *c > 100)));
            assert!(graphics.last_system_relative_time > 0);
            stop.store(true, Ordering::Release);
            assert!(graphics.capture().unwrap_err().contains("cancelled"));
            let (sender, _receiver) = mpsc::sync_channel(4);
            let audio = crate::process_audio::ProcessAudioSession::start(&source, sender).unwrap();
            let deadline = Instant::now() + Duration::from_secs(6);
            while !audio.is_active() {
                if let Some(error) = audio.take_error() {
                    panic!("Owned-process virtual loopback activation: {error}");
                }
                assert!(
                    Instant::now() < deadline,
                    "Owned-process loopback activation timed out"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
            audio.cancel();
            assert!(!audio.is_active());
            drop(audio);
        }
        unsafe {
            let _ = ShowWindow(test.0, SW_MINIMIZE);
        }
        assert!(capture.capture().unwrap_err().contains("minimized"));
        unsafe {
            let _ = DestroyWindow(test.0);
        }
        assert!(capture.capture().unwrap_err().contains("closed"));
    }
}
