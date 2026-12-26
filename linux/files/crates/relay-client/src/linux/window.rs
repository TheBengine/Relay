//! Relay's window on Linux. The browser surface is a program of its own (see
//! `shell.rs`); everything that decides something is here, as in the Windows
//! window in `web_shell.rs`, whose rules this follows step by step.
//!
//! The page's requests come over a socket file only this user can open, and
//! only with the word the window program was given at its start.

use super::{loopback, page_message, Client, PageOut, CLOSE_TO_TRAY, TRAY_AVAILABLE, UNREAD_COUNT, VIDEO_VISIBLE};
use crate::fluxer_bridge::{self, Host, HostEvent, Start};
use crate::linux::{shell, tray_host};
use crate::page_watch::{self, Next, UpdateStep, Watch};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// What the page has as its origin. It is the one of the Windows window.
const AUTHORITY: &str = "relay.localhost";
const ORIGIN: &str = "http://relay.localhost";

type Events = Arc<Mutex<mpsc::Sender<HostEvent>>>;

fn send(events: &Events, event: HostEvent) -> bool {
    events.lock().is_ok_and(|events| events.send(event).is_ok())
}

// ---------------------------------------------------------------------------
// Pictures of a call

pub(crate) type ViewTask = Box<dyn FnOnce(&()) + Send + 'static>;

/// Runs `run` on the thread that owns the memory for call pictures. The work
/// is dropped quietly when there is none.
pub(crate) fn with_webview(run: ViewTask) {
    static TASKS: OnceLock<Mutex<mpsc::Sender<ViewTask>>> = OnceLock::new();
    let tasks = TASKS.get_or_init(|| {
        let (sender, tasks) = mpsc::channel::<ViewTask>();
        let _ = std::thread::Builder::new().name("relay-pictures".into()).spawn(move || {
            for task in tasks {
                task(&());
            }
        });
        Mutex::new(sender)
    });
    if let Ok(tasks) = tasks.lock() {
        let _ = tasks.send(run);
    }
}

pub(super) fn request_repaint() {
    shell::tell(&serde_json::json!({"op": "badge", "count": UNREAD_COUNT.load(Ordering::Relaxed)}));
}

pub(crate) fn open_log_folder() -> bool {
    crate::client_log::folder().is_some_and(|folder| crate::linux::open(folder.as_os_str()).is_ok())
}

static FOCUSED: AtomicBool = AtomicBool::new(false);

/// The person is using Relay's window right now.
pub(crate) fn focused() -> bool {
    FOCUSED.load(Ordering::Relaxed)
}

// ---------------------------------------------------------------------------
// The window's size between runs

#[derive(Clone, Copy, PartialEq)]
struct Placement {
    width: f64,
    height: f64,
    maximized: bool,
}

const MIN_SIZE: [f64; 2] = [940.0, 500.0];

impl Placement {
    const DEFAULT: Self = Self { width: 1280.0, height: 800.0, maximized: false };

    fn read(file: &Path) -> Self {
        let saved = std::fs::read(file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
        saved.map_or(Self::DEFAULT, |saved| Self::DEFAULT.with(&saved))
    }

    /// The size `said` tells, where it makes sense.
    fn with(self, said: &serde_json::Value) -> Self {
        let side = |key: &str, least: f64, fallback: f64| {
            said.get(key)
                .and_then(|value| value.as_f64())
                .filter(|value| *value >= least && *value <= 16_000.0)
                .unwrap_or(fallback)
        };
        let maximized = said.get("maximized").and_then(|value| value.as_bool()) == Some(true);
        Self {
            width: side("width", MIN_SIZE[0], self.width),
            height: side("height", MIN_SIZE[1], self.height),
            maximized,
        }
    }

    fn write(&self, file: &Path) {
        let json = serde_json::json!({"width": self.width, "height": self.height, "maximized": self.maximized});
        let _ = std::fs::write(file, json.to_string());
    }
}

// ---------------------------------------------------------------------------
// The browser profile

/// Says that the next start begins with an empty browser profile.
const RESET_PROFILE: &str = "web-profile-reset";

/// Moves the browser profile aside when the recovery screen asked for it. One
/// old copy is kept: it holds the page's unsent drafts.
fn reset_profile(config: &Path, profile: &Path) {
    let asked = config.join(RESET_PROFILE);
    if !asked.exists() {
        return;
    }
    let old = config.join("web-profile-old");
    let _ = std::fs::remove_dir_all(&old);
    if profile.exists() && std::fs::rename(profile, &old).is_err() {
        log_line!("window", "the old interface data is in use; starting with it");
    } else {
        log_line!("window", "starting with a fresh interface");
    }
    let _ = std::fs::remove_file(&asked);
}

/// Starts a new Relay that waits until this one has ended.
fn restart_relay() -> bool {
    let Some(identity) = relay_protocol::installation::own_identity() else {
        return false;
    };
    // Keep an isolated profile isolated.
    let started = std::env::current_exe().and_then(|program| {
        std::process::Command::new(program)
            .args(std::env::args_os().skip(1).filter(|arg| {
                let arg = arg.to_string_lossy();
                !arg.starts_with("--wait-for-installer=") && arg != "--start-in-tray" && !arg.starts_with("relay:")
            }))
            .arg(format!("--wait-for-installer={identity}"))
            .spawn()
    });
    match started {
        Ok(_) => true,
        Err(error) => {
            log_line!("window", "Relay could not restart itself: {error}");
            false
        }
    }
}

// ---------------------------------------------------------------------------
// The window

/// Why the recovery screen is shown.
#[derive(Clone, Debug)]
enum Trouble {
    /// The interface did not appear.
    Silent,
    /// The bridge between the interface and Relay's core ended.
    Bridge(String),
    /// The last starts ended before the interface was up.
    Crashes,
}

/// What wakes the window's thread.
enum Happening {
    /// A message of the window program with this number, or its end.
    Shell(u64, Option<serde_json::Value>),
    /// Something else changed: look at everything.
    Look,
}

struct App {
    config: PathBuf,
    socket: PathBuf,
    secret: String,
    shared: Arc<loopback::Shared>,
    events: Events,
    happenings: mpsc::Sender<Happening>,
    shell: Option<shell::Shell>,
    /// The number of the window program in use; what older ones say is late.
    run: u64,
    /// It has said that its window is open.
    open: bool,
    /// When to start it again after it ended, and how often in a row it did.
    retry: Option<(Instant, u32)>,
    opened_at: Instant,
    watch: Watch,
    hung: Option<Instant>,
    trouble: Option<Trouble>,
    /// What the recovery screen shows now.
    shown: Option<serde_json::Value>,
    other_window: Arc<AtomicBool>,
    bridge_down: Arc<Mutex<Option<String>>>,
    show: Arc<AtomicBool>,
    ending: Arc<AtomicBool>,
    links: Option<crate::single_instance::Inbox>,
    placement_file: PathBuf,
    placement: Placement,
    visible: bool,
    /// Started with the PC: stay out of sight, unless there is no place for
    /// the icon until this time.
    hidden_until: Option<Instant>,
    tray: Option<serde_json::Value>,
    /// The window is to close for good.
    closing: bool,
}

impl App {
    fn open_shell(&mut self) -> Result<(), String> {
        self.shell = None;
        self.open = false;
        self.shown = None;
        self.tray = None;
        self.run += 1;
        self.opened_at = Instant::now();
        let first = serde_json::json!({
            "op": "window",
            "socket": self.socket,
            "secret": self.secret,
            "profile": self.config.join("web-profile"),
            "width": self.placement.width,
            "height": self.placement.height,
            "minWidth": MIN_SIZE[0],
            "minHeight": MIN_SIZE[1],
            "maximized": self.placement.maximized,
            "hidden": self.hidden_until.is_some() || !self.visible,
            "developer": cfg!(debug_assertions),
        });
        let happenings = Mutex::new(self.happenings.clone());
        let run = self.run;
        let shell = shell::Shell::open(&first, move |message| {
            if let Ok(happenings) = happenings.lock() {
                let _ = happenings.send(Happening::Shell(run, message));
            }
        })?;
        self.shell = Some(shell);
        // What the page is told from now on goes there.
        self.shared.attach(|text| {
            shell::tell(&serde_json::json!({"op": "host", "text": text}));
        });
        Ok(())
    }

    /// A message of the window program.
    fn heard(&mut self, message: &serde_json::Value) {
        let text = |key: &str| message.get(key).and_then(|value| value.as_str()).unwrap_or_default();
        let yes = |key: &str| message.get(key).and_then(|value| value.as_bool()) == Some(true);
        match text("op") {
            "open" => {
                self.open = true;
                crate::linux::keys::tell_window();
                request_repaint();
            }
            "page" => {
                let shared = self.shared.clone();
                let events = self.events.clone();
                page_message(
                    &move |event| send(&events, event),
                    Arc::new(move |out: PageOut| shared.to_page(out)),
                    text("text"),
                );
            }
            "visible" => {
                self.visible = yes("visible");
                VIDEO_VISIBLE.store(self.visible, Ordering::Relaxed);
            }
            "focus" => {
                FOCUSED.store(yes("focused"), Ordering::Relaxed);
                if !yes("focused") {
                    crate::linux::keys::from_window("", false);
                }
            }
            "size" => self.placement = self.placement.with(message),
            "close" => self.closed_by_person(),
            "tray" => match text("chosen") {
                "open" => self.show.store(true, Ordering::SeqCst),
                "previous" => crate::window_choice::choose(false),
                "quit" => self.closing = true,
                _ => {}
            },
            "notification" => {
                if let Some(id) = message.get("id").and_then(|id| id.as_u64()) {
                    crate::linux::notify::clicked(id);
                }
            }
            "recovery" => self.chosen(text("chosen")),
            "gone" => {
                log_line!("window", "the page's process ended ({})", text("reason"));
                self.page_ended();
            }
            "hangs" => {
                let now = Instant::now();
                // Long work can do that once.
                let again = self.hung.replace(now)
                    .is_some_and(|last| now.saturating_duration_since(last) < Duration::from_secs(30));
                if again {
                    self.go_back("it does not answer");
                }
            }
            "key" => crate::linux::keys::from_window(text("code"), yes("down")),
            "fault" => log_line!("window", "the window program reports a fault: {}", text("text")),
            _ => {}
        }
    }

    fn closed_by_person(&mut self) {
        let hide = CLOSE_TO_TRAY.load(Ordering::Relaxed)
            && !self.ending.load(Ordering::SeqCst)
            && TRAY_AVAILABLE.load(Ordering::Relaxed);
        if hide {
            // Calls and messages go on; the icon brings Relay back.
            shell::tell(&serde_json::json!({"op": "hide"}));
        } else {
            self.closing = true;
        }
    }

    fn page_ended(&mut self) {
        if self.trouble.is_some() {
            return;
        }
        match self.watch.reload(Instant::now()) {
            Next::Recover => self.show_trouble(Trouble::Silent),
            Next::GoBack => self.go_back("its browser process ended"),
            _ => self.load_again(),
        }
    }

    /// The window program ended without being told to.
    fn shell_ended(&mut self) {
        log_line!("window", "the window program ended");
        self.shell = None;
        self.open = false;
        FOCUSED.store(false, Ordering::Relaxed);
        let lived = self.opened_at.elapsed() > Duration::from_secs(60);
        let tries = if lived { 0 } else { self.retry.map_or(0, |(_, tries)| tries) } + 1;
        self.retry = Some((Instant::now() + Duration::from_millis(500 * u64::from(tries)), tries));
        self.watch.again();
    }

    /// One look at everything. Runs after every message and twice a second.
    fn look(&mut self) {
        let now = Instant::now();
        while let Some(incoming) = self.links.as_ref().and_then(|links| links.next()) {
            use crate::invitation_launch::Offer;
            // The other start gave up waiting: do not act on it late.
            if !incoming.current() {
                incoming.respond(Offer::Busy);
                continue;
            }
            if let crate::single_instance::Action::Open(invitation) = &incoming.action {
                send(&self.events, HostEvent::Invitation { link: invitation.link() });
            }
            self.show.store(true, Ordering::SeqCst);
            incoming.respond(Offer::Accepted);
        }
        if self.shell.is_none() {
            let (at, tries) = self.retry.unwrap_or((now, 0));
            if now < at {
                return;
            }
            if let Err(error) = self.open_shell() {
                log_line!("window", "{error}");
                self.retry = Some((now + Duration::from_secs(1), tries + 1));
            }
            if self.retry.is_some_and(|(_, tries)| tries >= 8) {
                self.shell = None;
                crate::start_problem::fatal("Its window ends again and again. Restart the PC, and install Relay again if that does not help.");
            }
            return;
        }
        if !self.open {
            return;
        }
        let place = tray_host::present();
        TRAY_AVAILABLE.store(place, Ordering::Relaxed);
        self.offer_tray();
        if self.hidden_until.is_some_and(|until| place || now >= until) {
            self.hidden_until = None;
            if !place {
                self.show.store(true, Ordering::SeqCst);
            }
        }
        if self.show.swap(false, Ordering::SeqCst) {
            self.hidden_until = None;
            shell::tell(&serde_json::json!({"op": "present"}));
        }
        if self.trouble.is_none() {
            if let Some(error) = self.bridge_down.lock().ok().and_then(|down| down.clone()) {
                self.show_trouble(Trouble::Bridge(error));
            }
        }
        if self.other_window.swap(false, Ordering::SeqCst) {
            self.start_over();
        }
        self.watch.shows(crate::window_choice::new_window());
        for event in page_watch::take_events() {
            self.watch.event(event);
        }
        if self.watch.up() && matches!(self.trouble, Some(Trouble::Silent)) {
            // It was only slow.
            log_line!("window", "the interface came up after all");
            self.hide_trouble();
        }
        if self.trouble.is_none() {
            match self.watch.turn(now) {
                Next::Wait => {}
                Next::Reload => {
                    log_line!("window", "the interface did not appear; loading it again");
                    self.load_again();
                }
                Next::GoBack => self.go_back("it did not appear"),
                Next::Recover => {
                    log_line!("window", "the interface did not appear again; showing the recovery screen");
                    self.show_trouble(Trouble::Silent);
                }
            }
        }
        self.draw_recovery();
    }

    /// The icon in the panel and its menu.
    fn offer_tray(&mut self) {
        let item = |id: &str, text: &str| serde_json::json!({"id": id, "label": crate::i18n::tr(text)});
        let mut items = vec![item("open", "tray-open")];
        // The way back that needs nothing in the window to work.
        if crate::window_choice::new_window() {
            items.push(item("previous", "tray-previous-window"));
        }
        items.push(item("quit", "tray-quit"));
        let items = serde_json::Value::from(items);
        if self.tray.as_ref() != Some(&items) {
            shell::tell(&serde_json::json!({"op": "tray", "items": items}));
            self.tray = Some(items);
        }
    }

    fn start_over(&mut self) {
        self.hung = None;
        self.trouble = None;
        self.watch.again();
        self.load_again();
    }

    /// The new window does not work on this PC: show the previous one.
    fn go_back(&mut self, why: &str) {
        if crate::window_choice::give_up(why) {
            self.start_over();
            self.watch.shows(false);
        }
    }

    fn load_again(&mut self) {
        shell::tell(&serde_json::json!({"op": "load"}));
    }

    fn show_trouble(&mut self, trouble: Trouble) {
        self.trouble = Some(trouble);
        // A fixed Relay may already be out: fetch it, but let the person
        // decide when to install it.
        send(&self.events, HostEvent::Update { install: false });
    }

    fn hide_trouble(&mut self) {
        self.trouble = None;
    }

    fn draw_recovery(&mut self) {
        let items = self.trouble.as_ref().map(recovery_screen);
        if items != self.shown {
            shell::tell(&serde_json::json!({"op": "recovery", "items": items}));
            self.shown = items;
        }
    }

    /// A button of the recovery screen.
    fn chosen(&mut self, button: &str) {
        if self.trouble.is_none() {
            return;
        }
        match button {
            "update" => {
                send(&self.events, HostEvent::Update { install: true });
            }
            "previous" => crate::window_choice::choose(false),
            "download" => {
                let _ = crate::linux::open(super::DOWNLOAD_PAGE_URL.as_ref());
            }
            "log" => {
                open_log_folder();
            }
            "again" => {
                log_line!("window", "the person tries again");
                self.watch.again();
                self.hide_trouble();
                self.load_again();
            }
            "restart" | "clean" => {
                if button == "clean" {
                    if let Err(error) = std::fs::write(self.config.join(RESET_PROFILE), b"") {
                        log_line!("window", "the fresh interface could not be prepared: {error}");
                    }
                }
                if restart_relay() {
                    self.closing = true;
                }
            }
            _ => {}
        }
    }
}

/// The words and buttons of the recovery screen, as on Windows.
fn recovery_screen(trouble: &Trouble) -> serde_json::Value {
    let (title, text) = match trouble {
        Trouble::Silent => (
            "Relay's interface did not start",
            "Relay is running, but its window stays empty. Try again first. If that does not help, a newer Relay may already have the fix.".to_owned(),
        ),
        Trouble::Bridge(error) => (
            "Relay stopped working",
            format!("Restart Relay to go on. Your messages and settings are kept.\n\n({error})"),
        ),
        Trouble::Crashes => (
            "Relay closed unexpectedly the last times it started",
            "You can open it as usual, or get the newest version first.".to_owned(),
        ),
    };
    let mut items = Vec::new();
    let mut add = |kind: &str, id: &str, text: &str| items.push(serde_json::json!({"kind": kind, "id": id, "text": text}));
    add("title", "", title);
    add("text", "", &text);
    match trouble {
        Trouble::Bridge(_) => add("main", "restart", "Restart Relay"),
        Trouble::Crashes => add("main", "again", "Open Relay"),
        Trouble::Silent => add("main", "again", "Try again"),
    }
    // Without the bridge nobody fetches an update.
    if !matches!(trouble, Trouble::Bridge(_)) {
        match page_watch::update_step() {
            UpdateStep::None => {}
            UpdateStep::Check => add("button", "update", "Look for a newer Relay"),
            UpdateStep::Newest => add("note", "", "This is the newest Relay."),
            UpdateStep::Working(text) => add("note", "", &text),
            UpdateStep::Download(version) => add("button", "update", &format!("Fetch Relay {version}")),
            UpdateStep::Install(version) => {
                add("main", "update", &format!("Install Relay {version} and restart"));
            }
            UpdateStep::Failed(problem) => {
                add("note", "", &problem);
                add("button", "update", "Look for a newer Relay");
            }
        }
    }
    if matches!(trouble, Trouble::Silent) {
        add("button", "clean", "Restart with a fresh interface");
        add("note", "", "Signs this window in again and forgets unsent drafts. Messages, keys and settings are kept.");
    }
    if !matches!(trouble, Trouble::Bridge(_)) && crate::window_choice::new_window() {
        add("button", "previous", "Use the previous window");
    }
    add("button", "download", "Get Relay from the download page");
    add("button", "log", "Open the log folder");
    items.into()
}

// ---------------------------------------------------------------------------
// Start and end

/// Closing waits for the connection (16 s at most) and the server on this PC.
/// Longer than this is a hang.
const EXIT_LIMIT: Duration = Duration::from_secs(25);

/// A closed window whose program hangs is worse than a crash: it is invisible,
/// and every new start is handed to it. So the end is certain.
fn end_within(limit: Duration) {
    let _ = std::thread::Builder::new().name("relay-exit".into()).spawn(move || {
        std::thread::sleep(limit);
        log_line!("exit", "closing took too long; ending Relay now");
        // SAFETY: ends this process without running anything more of it.
        unsafe { libc::_exit(0) };
    });
}

/// The end of the session or of the PC, and Ctrl+C in a terminal.
fn on_signals(run: impl Fn() + Send + 'static) {
    use tokio::signal::unix::{signal, SignalKind};
    let _ = std::thread::Builder::new().name("relay-signals".into()).spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
            return;
        };
        runtime.block_on(async move {
            let kinds = (
                signal(SignalKind::terminate()),
                signal(SignalKind::interrupt()),
                signal(SignalKind::hangup()),
            );
            let (Ok(mut end), Ok(mut stop), Ok(mut gone)) = kinds else {
                return;
            };
            tokio::select! {
                _ = end.recv() => {}
                _ = stop.recv() => {}
                _ = gone.recv() => {}
            }
            run();
        });
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    client: Client,
    config: PathBuf,
    events: mpsc::Sender<HostEvent>,
    inbox: mpsc::Receiver<HostEvent>,
    wake: impl Fn() + Send + Sync + 'static,
    start: Start,
    links: Option<crate::single_instance::Inbox>,
    previous: crate::client_log::Previous,
) -> i32 {
    let start_in_tray = std::env::args().any(|arg| arg == "--start-in-tray");
    reset_profile(&config, &config.join("web-profile"));
    let folder = match crate::linux::runtime_dir() {
        Ok(folder) => folder,
        Err(error) => crate::start_problem::fatal(&error),
    };
    let socket = folder.join(format!("window-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&socket);
    let listener = match std::os::unix::net::UnixListener::bind(&socket) {
        Ok(listener) => listener,
        Err(error) => crate::start_problem::fatal(&format!("Its window has no way to reach it: {error}")),
    };
    let secret = uuid::Uuid::new_v4().simple().to_string();
    let shared = loopback::shared_for(AUTHORITY.to_owned(), client, events.clone());
    {
        let (shared, secret) = (shared.clone(), secret.clone());
        let _ = std::thread::Builder::new()
            .name("relay-page-files".into())
            .spawn(move || loopback::serve_window(listener, shared, secret));
    }
    let events: Events = Arc::new(Mutex::new(events));
    let crashes = previous.failed_starts >= 2
        // The new window may be why. If not, the next start says so.
        && !crate::window_choice::cut_off("Relay ended before it was up, twice");
    if crashes {
        send(&events, HostEvent::Update { install: false });
    }
    let (happenings, heard) = mpsc::channel();
    let look: Arc<dyn Fn() + Send + Sync> = Arc::new({
        let happenings = Mutex::new(happenings.clone());
        move || {
            if let Ok(happenings) = happenings.lock() {
                let _ = happenings.send(Happening::Look);
            }
        }
    });
    let flag = || Arc::new(AtomicBool::new(false));
    let (show, ending, other_window) = (flag(), flag(), flag());
    // Sets a flag and has the window's thread look at it.
    let raise = |flag: &Arc<AtomicBool>| {
        let (flag, look) = (flag.clone(), look.clone());
        move || {
            flag.store(true, Ordering::SeqCst);
            look();
        }
    };
    let host = Host {
        origin: ORIGIN.to_owned(),
        gateway: format!("ws://{AUTHORITY}/gateway"),
        deliver: Box::new({
            let shared = shared.clone();
            move |json| shared.to_page(PageOut::Deliver(json))
        }),
        token: Some(super::saved_page_token(&config)),
        close: Box::new(raise(&ending)),
        show: Box::new(raise(&show)),
    };
    crate::window_choice::on_change(Box::new(raise(&other_window)));
    on_signals(raise(&ending));
    tray_host::watch({
        let look = look.clone();
        move || look()
    });
    if let Some(links) = &links {
        let look = look.clone();
        links.attach(move || look());
    }
    let bridge_down = Arc::new(Mutex::new(None));
    let bridge = {
        let (ended, look, config) = (bridge_down.clone(), look.clone(), config.clone());
        std::thread::Builder::new().name("relay-bridge".into()).spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                fluxer_bridge::run(inbox, wake, host, &config, start)
            }));
            let error = match result {
                Ok(Ok(())) => return,
                Ok(Err(error)) => error,
                Err(_) => "an internal fault".to_owned(),
            };
            log_line!("window", "the bridge ended: {error}");
            if let Ok(mut ended) = ended.lock() {
                *ended = Some(error);
            }
            look();
        })
    };
    let bridge = match bridge {
        Ok(bridge) => bridge,
        Err(error) => crate::start_problem::fatal(&error.to_string()),
    };
    let placement_file = config.join("web-window.json");
    let mut app = App {
        placement: Placement::read(&placement_file),
        placement_file,
        config,
        socket: socket.clone(),
        secret,
        shared,
        events,
        happenings,
        shell: None,
        run: 0,
        open: false,
        retry: None,
        opened_at: Instant::now(),
        watch: Watch::new(),
        hung: None,
        trouble: crashes.then_some(Trouble::Crashes),
        shown: None,
        other_window,
        bridge_down,
        show,
        ending: ending.clone(),
        links,
        visible: !start_in_tray,
        // The panel can come up after Relay when both start with the PC.
        hidden_until: start_in_tray.then(|| Instant::now() + Duration::from_secs(20)),
        tray: None,
        closing: false,
    };
    while !app.closing && !ending.load(Ordering::SeqCst) {
        app.look();
        let Ok(first) = heard.recv_timeout(Duration::from_millis(500)) else {
            continue;
        };
        for happening in std::iter::once(first).chain(heard.try_iter()) {
            match happening {
                Happening::Shell(run, message) if run == app.run => match message {
                    Some(message) => app.heard(&message),
                    None => app.shell_ended(),
                },
                Happening::Shell(..) | Happening::Look => {}
            }
        }
    }
    app.placement.write(&app.placement_file);
    end_within(EXIT_LIMIT);
    crate::client_log::end_run();
    if app.trouble.is_none() && app.watch.closed_while_empty() {
        crate::window_choice::cut_off("Relay was closed while it was empty");
    }
    // The window is gone before any network or server is waited for.
    shell::tell(&serde_json::json!({"op": "end"}));
    send(&app.events, HostEvent::Quit);
    app.shell = None;
    // The bridge saves its state.
    let _ = bridge.join();
    let _ = std::fs::remove_file(&socket);
    0
}
