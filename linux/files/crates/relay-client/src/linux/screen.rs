//! Screens and windows to share. In an X11 session Relay lists them itself, as
//! on Windows. In a Wayland session only the desktop may show what is open: it
//! asks the person with its own window, and Relay's list has one entry that
//! leads there.
use crate::capture::{CaptureSource, SourceKind};
use image::{DynamicImage, RgbaImage};
use livekit::webrtc::desktop_capturer::{
    CaptureError, DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions, DesktopFrame,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex, Once,
    },
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::{
        randr::ConnectionExt as _,
        xfixes::ConnectionExt as _,
        xproto::{AtomEnum, ConnectionExt as _, MapState},
    },
    rust_connection::RustConnection,
};

/// The entry that opens the desktop's own choice.
const ASK: &str = "monitor:ask-the-desktop";
/// The same with the sound of one app; its process number follows. The desktop
/// does not say whose window was chosen, so the person says whose sound it is.
const ASK_WITH_SOUND: &str = "window:0:";

/// The shares that the desktop was asked for and that show something.
static CHOSEN: AtomicUsize = AtomicUsize::new(0);

/// Did the person answer the desktop's question? Before that nobody may hear
/// the app either.
pub(crate) fn chosen(window: u32) -> bool {
    window != 0 || CHOSEN.load(Ordering::Acquire) > 0
}

fn asks(source: &CaptureSource) -> bool {
    source.id == ASK || source.id.starts_with(ASK_WITH_SOUND)
}

pub(crate) fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
        && std::env::var("XDG_SESSION_TYPE").map_or(true, |kind| kind != "x11")
}

struct X {
    connection: RustConnection,
    root: u32,
}

impl X {
    fn open() -> Result<Self, String> {
        let (connection, screen) = x11rb::connect(None).map_err(|error| format!("Open the display: {error}"))?;
        let root = connection.setup().roots.get(screen).ok_or("Open the display: it has no screen")?.root;
        Ok(Self { connection, root })
    }

    fn monitors(&self) -> Option<Vec<CaptureSource>> {
        let found = self.connection.randr_get_monitors(self.root, true).ok()?.reply().ok()?;
        Some(found.monitors.iter().enumerate().map(|(index, monitor)| CaptureSource {
            id: format!("monitor:{}", monitor.name),
            name: format!("Display {}{}", index + 1, if monitor.primary { " (primary)" } else { "" }),
            kind: SourceKind::Monitor,
            width: monitor.width.into(),
            height: monitor.height.into(),
        }).collect())
    }

    fn property(&self, window: u32, name: &[u8]) -> Option<x11rb::protocol::xproto::GetPropertyReply> {
        let atom = self.connection.intern_atom(true, name).ok()?.reply().ok()?.atom;
        self.connection.get_property(false, window, atom, AtomEnum::ANY, 0, 1024).ok()?.reply().ok()
    }

    /// The process that says it owns a window.
    fn process(&self, window: u32) -> Option<u32> {
        self.property(window, b"_NET_WM_PID")?.value32()?.next()
    }

    fn size(&self, window: u32) -> Option<(u32, u32)> {
        let shape = self.connection.get_geometry(window).ok()?.reply().ok()?;
        Some((shape.width.into(), shape.height.into()))
    }

    fn shown(&self, window: u32) -> bool {
        self.connection.get_window_attributes(window).ok()
            .and_then(|asked| asked.reply().ok())
            .is_some_and(|found| found.map_state == MapState::VIEWABLE)
    }

    fn class(&self, window: u32) -> String {
        self.property(window, b"WM_CLASS")
            .map(|found| String::from_utf8_lossy(&found.value).to_lowercase())
            .unwrap_or_default()
    }

    /// The place of a window or a display on the whole desktop.
    fn place(&self, target: Target) -> Option<(i32, i32)> {
        match target {
            Target::Window(window) => {
                let at = self.connection.translate_coordinates(window, self.root, 0, 0).ok()?.reply().ok()?;
                Some((at.dst_x.into(), at.dst_y.into()))
            }
            Target::Monitor(name) => {
                let found = self.connection.randr_get_monitors(self.root, true).ok()?.reply().ok()?;
                let monitor = found.monitors.iter().find(|monitor| monitor.name == name)?;
                Some((monitor.x.into(), monitor.y.into()))
            }
        }
    }

    /// Draws the pointer where it is, as other people's screens show it.
    fn draw_pointer(&self, picture: &mut RgbaImage, target: Target) -> Option<()> {
        if let Target::Window(window) = target {
            // Over another window in front of this one it is not part of it.
            let mut under = self.connection.query_pointer(self.root).ok()?.reply().ok()?.child;
            for _ in 0..8 {
                if under == 0 || under == window {
                    break;
                }
                under = self.connection.query_pointer(under).ok()?.reply().ok()?.child;
            }
            if under != window {
                return None;
            }
        }
        let pointer = self.connection.xfixes_get_cursor_image().ok()?.reply().ok()?;
        let (x, y) = self.place(target)?;
        let left = i32::from(pointer.x) - i32::from(pointer.xhot) - x;
        let top = i32::from(pointer.y) - i32::from(pointer.yhot) - y;
        let width = i32::from(pointer.width).max(1);
        for (index, pixel) in pointer.cursor_image.iter().enumerate() {
            let at = (left + index as i32 % width, top + index as i32 / width);
            let (Ok(x), Ok(y)) = (u32::try_from(at.0), u32::try_from(at.1)) else { continue };
            if x >= picture.width() || y >= picture.height() {
                continue;
            }
            let [blue, green, red, alpha] = pixel.to_le_bytes();
            let under = picture.get_pixel_mut(x, y);
            for (channel, over) in [red, green, blue].into_iter().enumerate() {
                // The colours already carry their own share of the cover.
                let kept = u32::from(under.0[channel]) * u32::from(255 - alpha) / 255;
                under.0[channel] = (kept + u32::from(over)).min(255) as u8;
            }
        }
        Some(())
    }
}

#[derive(Clone, Copy)]
enum Target {
    Monitor(u32),
    Window(u32),
}

impl Target {
    fn of(source: &CaptureSource) -> Option<Self> {
        match source.kind {
            SourceKind::Monitor => source.id.strip_prefix("monitor:")?.parse().ok().map(Self::Monitor),
            SourceKind::Window => {
                let handle = source.id.strip_prefix("window:")?.split(':').next()?;
                u32::from_str_radix(handle, 16).ok().map(Self::Window)
            }
            SourceKind::Camera => None,
        }
    }

    fn number(self) -> u64 {
        match self {
            Self::Monitor(number) | Self::Window(number) => number.into(),
        }
    }
}

/// The window and the process an app's sound is asked of.
pub(crate) fn window_of(source: &CaptureSource) -> Option<(u32, u32)> {
    let mut parts = source.id.strip_prefix("window:")?.split(':');
    let window = u32::from_str_radix(parts.next()?, 16).ok()?;
    let process = parts.next()?.parse().ok().filter(|process| *process > 0)?;
    Some((window, process))
}

/// The window is still there and still that process's.
pub(crate) fn still_owned(window: u32, process: u32) -> bool {
    // The desktop itself ends a share that it chose.
    window == 0 || X::open().is_ok_and(|x| x.process(window) == Some(process))
}

fn capturer(kind: DesktopCaptureSourceType) -> Result<DesktopCapturer, String> {
    let mut options = DesktopCapturerOptions::new(kind);
    options.set_include_cursor(true);
    DesktopCapturer::new(options).ok_or_else(|| "This desktop does not let Relay show its screen.".into())
}

pub(crate) fn sources() -> Result<Vec<CaptureSource>, String> {
    if wayland() {
        let entry = |id: String, name: String, kind| CaptureSource { id, name, kind, width: 0, height: 0 };
        let mut sources = vec![entry(ASK.into(), "Choose a screen or window".into(), SourceKind::Monitor)];
        sources.extend(crate::process_audio::playing().into_iter().map(|(process, name)| {
            entry(format!("{ASK_WITH_SOUND}{process}"), format!("{name}, with sound"), SourceKind::Window)
        }));
        return Ok(sources);
    }
    let x = X::open()?;
    let mut sources = x.monitors().ok_or("Enumerate displays: the display did not answer")?;
    for window in capturer(DesktopCaptureSourceType::Window)?.get_source_list() {
        let Ok(handle) = u32::try_from(window.id()) else { continue };
        let (Some((width, height)), title) = (x.size(handle), window.title()) else { continue };
        let own = x.class(handle).split('\0').any(|class| class == "relay" || class == "relay-window");
        if own || title.trim().is_empty() || width < 32 || height < 32 || !x.shown(handle) {
            continue;
        }
        sources.push(CaptureSource {
            id: format!("window:{handle:x}:{}", x.process(handle).unwrap_or(0)),
            name: title,
            kind: SourceKind::Window,
            width,
            height,
        });
    }
    Ok(sources)
}

fn picture(frame: &DesktopFrame) -> Option<RgbaImage> {
    let (width, height) = (u32::try_from(frame.width()).ok()?, u32::try_from(frame.height()).ok()?);
    let row = width as usize * 4;
    let mut pixels = Vec::with_capacity(row * height as usize);
    for line in frame.data().chunks(frame.stride() as usize).take(height as usize) {
        for pixel in line.get(..row)?.chunks_exact(4) {
            pixels.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
        }
    }
    RgbaImage::from_raw(width, height, pixels)
}

/// The desktop answers over the main loop of GLib. Nothing else in Relay runs
/// one, so this keeps one going from the first time the desktop is asked.
fn keep_main_loop() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = std::thread::Builder::new().name("relay-desktop-answers".into()).spawn(|| {
            type New = unsafe extern "C" fn(*mut libc::c_void, i32) -> *mut libc::c_void;
            type Run = unsafe extern "C" fn(*mut libc::c_void);
            // SAFETY: the library stays loaded, and these are its functions as
            // its documentation gives them.
            unsafe {
                let library = libc::dlopen(c"libglib-2.0.so.0".as_ptr(), libc::RTLD_NOW);
                if library.is_null() {
                    log_line!("share", "GLib is missing: the desktop cannot be asked for a screen");
                    return;
                }
                let (new, run) = (libc::dlsym(library, c"g_main_loop_new".as_ptr()), libc::dlsym(library, c"g_main_loop_run".as_ptr()));
                if new.is_null() || run.is_null() {
                    return;
                }
                let new: New = std::mem::transmute(new);
                let run: Run = std::mem::transmute(run);
                run(new(std::ptr::null_mut(), 0));
            }
        });
    });
}

/// The desktop's question does not know that it belongs to Relay, and KDE opens
/// it behind the window in use. Relay's window steps aside until it is answered.
struct Aside;

impl Aside {
    fn step() -> Self {
        crate::linux::shell::tell(&serde_json::json!({"op": "aside", "aside": true}));
        Self
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        crate::linux::shell::tell(&serde_json::json!({"op": "aside", "aside": false}));
    }
}

type Latest = Arc<Mutex<Option<Result<RgbaImage, CaptureError>>>>;

/// One share. It is made and used on the thread that captures.
pub(crate) struct ScreenCapture {
    capturer: DesktopCapturer,
    latest: Latest,
    /// What is captured in an X11 session, and the display it is on.
    seen: Option<(X, Target)>,
    stop: Arc<AtomicBool>,
    started: bool,
    aside: Option<Aside>,
}

impl ScreenCapture {
    pub(crate) fn open(source: &CaptureSource, stop: Arc<AtomicBool>) -> Result<Self, String> {
        let asked = asks(source);
        let (kind, seen) = if asked {
            keep_main_loop();
            (DesktopCaptureSourceType::Generic, None)
        } else {
            let target = Target::of(source).ok_or("Select a display or window to share")?;
            let x = X::open()?;
            let _ = x.connection.xfixes_query_version(5, 0).ok().and_then(|asked| asked.reply().ok());
            (match target {
                Target::Monitor(_) => DesktopCaptureSourceType::Screen,
                Target::Window(_) => DesktopCaptureSourceType::Window,
            }, Some((x, target)))
        };
        let mut capturer = capturer(kind)?;
        let chosen = match &seen {
            None => None,
            Some((_, target)) => Some(
                capturer.get_source_list().into_iter()
                    .find(|source| source.id() == target.number())
                    .ok_or("The selected display or window is no longer available")?,
            ),
        };
        let latest = Latest::default();
        capturer.start_capture(chosen, {
            let latest = latest.clone();
            move |result: Result<DesktopFrame, CaptureError>| {
                let result = result.and_then(|frame| picture(&frame).ok_or(CaptureError::Temporary));
                if let Ok(mut latest) = latest.lock() {
                    *latest = Some(result);
                }
            }
        });
        Ok(Self { capturer, latest, seen, stop, started: false, aside: asked.then(Aside::step) })
    }

    pub(crate) fn describe(&self) -> &'static str {
        if self.seen.is_some() { "X11 · CPU" } else { "PipeWire · CPU" }
    }

    pub(crate) fn next(&mut self) -> Result<DynamicImage, String> {
        // The person may look at the desktop's question for a while.
        let patience = match (&self.seen, self.started) {
            (None, false) => Duration::from_secs(300),
            _ => Duration::from_secs(3),
        };
        let began = Instant::now();
        loop {
            if self.stop.load(Ordering::Acquire) {
                return Err("Screen sharing was stopped".into());
            }
            self.capturer.capture_frame();
            let result = self.latest.lock().ok().and_then(|mut latest| latest.take());
            match result {
                Some(Ok(mut picture)) => {
                    if !self.started && self.seen.is_none() {
                        CHOSEN.fetch_add(1, Ordering::AcqRel);
                    }
                    self.started = true;
                    self.aside = None;
                    if let Some((x, target)) = &self.seen {
                        x.draw_pointer(&mut picture, *target);
                    }
                    return Ok(DynamicImage::ImageRgba8(picture));
                }
                Some(Err(CaptureError::Permanent)) => {
                    return Err(match (&self.seen, self.started) {
                        (None, false) => "Nothing was chosen to share.",
                        (None, true) => "The desktop stopped the share.",
                        _ => "The shared window is closed, replaced, hidden or minimized. Restore it or choose another source.",
                    }.into());
                }
                _ if began.elapsed() > patience => {
                    return Err("The shared window is closed, replaced, hidden or minimized. Restore it or choose another source.".into());
                }
                _ => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }
}

impl Drop for ScreenCapture {
    fn drop(&mut self) {
        if self.started && self.seen.is_none() {
            CHOSEN.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

/// A small picture for the list. The Wayland entries have none.
pub(crate) fn picture_of(source: &CaptureSource) -> Option<RgbaImage> {
    if asks(source) {
        return None;
    }
    let mut capture = ScreenCapture::open(source, Arc::default()).ok()?;
    capture.capturer.capture_frame();
    let picture = capture.latest.lock().ok()?.take()?.ok()?;
    let (width, height) = crate::share_thumbnails::fit(picture.width(), picture.height());
    Some(image::imageops::thumbnail(&picture, width, height))
}

/// Each camera has a second device file that gives no pictures.
pub(crate) fn gives_pictures(index: u32) -> bool {
    #[repr(C)]
    struct Capability {
        driver: [u8; 16],
        card: [u8; 32],
        bus: [u8; 32],
        version: u32,
        capabilities: u32,
        device: u32,
        reserved: [u32; 3],
    }
    const QUERY: libc::c_ulong = 0x8068_5600;
    const PICTURES: u32 = 1;
    use std::os::{fd::AsRawFd, unix::fs::OpenOptionsExt};
    let Ok(file) = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(format!("/dev/video{index}")) else {
        return false;
    };
    // SAFETY: plain numbers, for which zero is a value.
    let mut found: Capability = unsafe { std::mem::zeroed() };
    // SAFETY: the request writes exactly this structure.
    let result = unsafe { libc::ioctl(file.as_raw_fd(), QUERY as _, &raw mut found) };
    result == 0 && found.device & PICTURES != 0
}
