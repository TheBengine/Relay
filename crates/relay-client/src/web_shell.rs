//! The entry point of `relay-web`: the window that shows Fluxer's client on
//! top of Relay's core.
//!
//! The page runs as a plain web page on one origin that serves the installed
//! client files, the discovery document, the API and media. Nothing is loaded
//! from the network, and keys and Relay sessions never enter the page.

#[cfg(feature = "web-ui-loopback")]
use crate::fluxer_bridge::{self, Host};
use crate::fluxer_bridge::{HostEvent, Start};
use std::path::PathBuf;
use std::sync::mpsc;

/// The installed interface files. A shipped Relay carries them as one
/// archive (`web.zip`), so the updater checks a single file; a developer
/// build can point at the folder the build script wrote.
#[derive(Clone)]
pub(crate) struct Client(std::sync::Arc<ClientFiles>);

enum ClientFiles {
    Folder(PathBuf),
    Archive(Archive),
}

/// `web.zip`, read by several requests at once. Each reader needs its own
/// file position, so idle readers wait in a small pool. Unpacked files are
/// kept in memory up to a budget: the page asks for the same scripts,
/// pictures and sounds again and again, and unpacking them each time made
/// every click wait.
struct Archive {
    path: PathBuf,
    idle: std::sync::Mutex<Vec<zip::ZipArchive<std::fs::File>>>,
    kept: std::sync::Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    files: std::collections::HashMap<String, std::sync::Arc<Vec<u8>>>,
    bytes: usize,
}

impl Kept {
    /// Memory for unpacked files. The interface's ordinary files are a few
    /// tens of MB.
    const BUDGET: usize = 160 * 1024 * 1024;
    const LARGEST: usize = 8 * 1024 * 1024;
}

impl Archive {
    const IDLE_READERS: usize = 4;

    fn open(path: &std::path::Path) -> Option<Self> {
        let first = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
        Some(Self {
            path: path.to_owned(),
            idle: std::sync::Mutex::new(vec![first]),
            kept: std::sync::Mutex::new(Kept::default()),
        })
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self
            .kept
            .lock()
            .ok()
            .and_then(|kept| kept.files.get(name).cloned())
        {
            return Some(bytes.as_ref().clone());
        }
        let reader = self.idle.lock().ok().and_then(|mut idle| idle.pop());
        let mut reader = match reader {
            Some(reader) => reader,
            None => zip::ZipArchive::new(std::fs::File::open(&self.path).ok()?).ok()?,
        };
        let unpacked = Self::unpack(&mut reader, name);
        if let Ok(mut idle) = self.idle.lock() {
            if idle.len() < Self::IDLE_READERS {
                idle.push(reader);
            }
        }
        let (bytes, was_packed) = unpacked?;
        // One that lies in the archive as it is comes from Windows' own cache.
        if was_packed && bytes.len() <= Kept::LARGEST {
            if let Ok(mut kept) = self.kept.lock() {
                if kept.bytes + bytes.len() <= Kept::BUDGET && !kept.files.contains_key(name) {
                    kept.bytes += bytes.len();
                    kept.files
                        .insert(name.to_owned(), std::sync::Arc::new(bytes.clone()));
                }
            }
        }
        Some(bytes)
    }

    fn unpack(reader: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<(Vec<u8>, bool)> {
        use std::io::Read;
        let mut file = reader.by_name(name).ok()?;
        let was_packed = file.compression() != zip::CompressionMethod::Stored;
        let mut bytes = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut bytes).ok()?;
        Some((bytes, was_packed))
    }
}

impl Client {
    fn open(path: &std::path::Path) -> Result<Self, String> {
        let missing = || {
            format!(
                "Relay's interface files are missing: no index.html in {}",
                path.display()
            )
        };
        let files = if path.is_file() {
            ClientFiles::Archive(Archive::open(path).ok_or_else(missing)?)
        } else {
            ClientFiles::Folder(path.to_owned())
        };
        let client = Self(std::sync::Arc::new(files));
        if client.read("index.html").is_none() {
            return Err(missing());
        }
        Ok(client)
    }

    /// One file, by its path inside the client (`assets/app.js`).
    #[cfg_attr(not(any(windows, feature = "web-ui-loopback")), allow(dead_code))]
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        match &*self.0 {
            ClientFiles::Folder(folder) => std::fs::read(folder.join(path)).ok(),
            ClientFiles::Archive(archive) => archive.read(path),
        }
    }

    #[cfg_attr(not(any(windows, feature = "web-ui-loopback")), allow(dead_code))]
    fn page(&self) -> Option<String> {
        let new = crate::window_choice::new_window().then(|| self.read(crate::window_choice::PAGE)).flatten();
        String::from_utf8(new.or_else(|| self.read("index.html"))?).ok()
    }
}

/// The page and its files need nothing from the bridge: they are read at once,
/// also while it is still starting or busy with something else.
#[cfg(any(windows, feature = "web-ui-loopback"))]
fn file_asked_for(method: &str, path_and_query: &str) -> Option<crate::fluxer_bridge::HttpReply> {
    use relay_fluxer_bridge::rest::{classify, Target};
    match classify(method, path_and_query, &[]) {
        Target::Asset(path) => Some(crate::fluxer_bridge::HttpReply::File(path)),
        Target::Page => Some(crate::fluxer_bridge::HttpReply::Page),
        _ => None,
    }
}

/// How long the page may keep a file. Files under `assets/` carry a hash of
/// their content in their name, so a new Relay version brings new names and
/// the old copy can be kept for good. Everything else is asked for again.
#[cfg_attr(not(any(windows, feature = "web-ui-loopback")), allow(dead_code))]
fn cache_control(path: &str) -> &'static str {
    if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-store"
    }
}

#[cfg_attr(not(any(windows, feature = "web-ui-loopback")), allow(dead_code))]
struct Options {
    /// The built client (`index.html`, `assets/`): a folder or one archive.
    client: Client,
    /// Serve on this loopback port for a browser. Developer builds only.
    loopback: Option<u16>,
}

fn options() -> Result<Options, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|index| args.get(index + 1))
            .cloned()
    };
    let client = value("--client")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("RELAY_WEB_CLIENT").map(PathBuf::from))
        .or_else(default_client)
        .ok_or("Relay could not find its interface files.")?;
    let client = Client::open(&client)?;
    let loopback = match value("--loopback") {
        Some(port) => Some(
            port.parse::<u16>()
                .map_err(|_| "--loopback needs a port number".to_owned())?,
        ),
        None => None,
    };
    Ok(Options { client, loopback })
}

/// The interface files a shipped Relay carries beside its program: one
/// archive, or a folder in a developer build.
fn default_client() -> Option<PathBuf> {
    let folder = std::env::current_exe().ok()?.parent()?.to_owned();
    let archive = folder.join("web.zip");
    Some(if archive.is_file() {
        archive
    } else {
        folder.join("web")
    })
}

const DOWNLOAD_PAGE_URL: &str = "https://github.com/TheBengine/Relay/releases/latest";
const WEBVIEW2_DOWNLOAD_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

/// Opens a native Windows prompt with Yes/No and opens `url` via `ShellExecuteW`
/// (no console window) if the person chooses Yes.
fn show_native_link_dialog(title: &str, message: &str, url: &str, quiet: bool) {
    log_line!("start", "{message}");
    if quiet {
        return;
    }
    #[cfg(windows)]
    unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::{
            MessageBoxW, IDYES, MB_ICONERROR, MB_YESNO, SW_SHOWNORMAL,
        };
        let body: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
        let caption: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        if MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(caption.as_ptr()),
            MB_ICONERROR | MB_YESNO,
        ) == IDYES
        {
            let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
            let target: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
            let _ = ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(target.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = (title, url);
}

/// Native repair dialog shown when installation startup verification fails (G15).
pub(crate) fn show_installation_repair_dialog(quiet: bool) {
    show_native_link_dialog(
        "Relay — Installation needs repair",
        "Installation needs repair. Run the Relay installer again.\n\nOpen the Relay download page now?",
        DOWNLOAD_PAGE_URL,
        quiet,
    );
}

/// Cleans up legacy classic-interface keys from `preferences.json` through the
/// protected `preferences_file` helper (never overwriting an unreadable file)
/// and deletes any stale `web-window-failed` mark from Relay 2.0.x.
fn migrate_from_classic(config: &std::path::Path) {
    let failed_mark = config.join("web-window-failed");
    if failed_mark.exists() {
        let _ = std::fs::remove_file(&failed_mark);
    }
    let prefs_path = config.join("preferences.json");
    if let Ok(Some(mut map)) = crate::preferences_file::read(&prefs_path) {
        if map.remove("classic_ui").is_some() {
            if let Err(error) = crate::preferences_file::write(&prefs_path, &map) {
                log_line!("window", "could not clean up legacy classic_ui preference: {error}");
            }
        }
    }
}

#[cfg(test)]
mod migration_tests {
    use super::migrate_from_classic;
    use serde_json::json;

    #[test]
    fn upgrade_removes_classic_ui_and_failed_mark_while_keeping_other_settings() {
        let dir = tempfile::tempdir().unwrap();
        let prefs_path = dir.path().join("preferences.json");
        let mark_path = dir.path().join("web-window-failed");
        let mut prefs = serde_json::Map::new();
        prefs.insert("classic_ui".into(), json!(true));
        prefs.insert("close_to_tray".into(), json!(false));
        prefs.insert("server".into(), json!("https://friends.example"));
        crate::preferences_file::write(&prefs_path, &prefs).unwrap();
        std::fs::write(&mark_path, "2.0.1").unwrap();

        migrate_from_classic(dir.path());

        assert!(!mark_path.exists());
        let after = crate::preferences_file::read(&prefs_path).unwrap().unwrap();
        assert!(!after.contains_key("classic_ui"));
        assert_eq!(after.get("close_to_tray"), Some(&json!(false)));
        assert_eq!(after.get("server"), Some(&json!("https://friends.example")));
    }

    #[test]
    fn upgrade_never_overwrites_an_unreadable_preferences_file() {
        let dir = tempfile::tempdir().unwrap();
        let prefs_path = dir.path().join("preferences.json");
        let corrupt = b"RLYPREF1 unreadable bytes";
        std::fs::write(&prefs_path, corrupt).unwrap();

        migrate_from_classic(dir.path());

        assert_eq!(std::fs::read(&prefs_path).unwrap(), corrupt);
    }
}

#[cfg(test)]
mod startup_tests {
    #[test]
    fn start_honors_remember_session_and_always_resumes_guest_places() {
        let map = |value: serde_json::Value| value.as_object().cloned().unwrap();
        let member = serde_json::json!({
            "server": "https://a.example",
            "remember_session": true,
            "communities": [{"url": "https://a.example", "server_id": "id-a", "name": "A"}]
        });
        assert!(matches!(
            super::start_from_preferences(Some(&map(member.clone()))),
            super::Start::Resume { ref url, ref expected_server_id }
                if url == "https://a.example" && expected_server_id.as_deref() == Some("id-a")
        ));
        let forgotten = serde_json::json!({
            "server": "https://a.example",
            "remember_session": false,
            "communities": [{"url": "https://a.example", "server_id": "id-a", "name": "A"}]
        });
        assert!(matches!(
            super::start_from_preferences(Some(&map(forgotten))),
            super::Start::Nothing
        ));
        let guest = serde_json::json!({
            "server": "https://a.example",
            "remember_session": false,
            "communities": [
                {"url": "https://a.example", "server_id": "id-a", "name": "A"},
                {"url": "https://g.example", "server_id": "id-g", "name": "G", "guest": true}
            ]
        });
        assert!(matches!(
            super::start_from_preferences(Some(&map(guest))),
            super::Start::Resume { ref url, ref expected_server_id }
                if url == "https://g.example" && expected_server_id.as_deref() == Some("id-g")
        ));
    }

    #[test]
    fn first_start_clipboard_only_reads_once_on_a_fresh_profile() {
        struct Fake {
            text: Option<String>,
            reads: usize,
        }
        impl crate::invitation_clipboard::ClipboardSource for Fake {
            fn text(&mut self) -> Option<String> {
                self.reads += 1;
                self.text.clone()
            }
        }
        let invite = crate::invitation::Invitation::new(
            "http://127.0.0.1:4580",
            "00000000-0000-4000-8000-000000000001",
            "WELCOME",
        )
        .unwrap()
        .browser_link();
        let mut fake = Fake {
            text: Some(invite),
            reads: 0,
        };
        let found = super::first_start_link(false, false, None, &mut fake);
        assert!(found.is_some());
        assert_eq!(fake.reads, 1);
        // Existing community or initial deep link never touches the clipboard.
        let used = serde_json::json!({"communities": [{"url": "https://a.example"}]})
            .as_object()
            .cloned()
            .unwrap();
        assert!(super::first_start_link(false, false, Some(&used), &mut fake).is_none());
        assert!(super::first_start_link(true, false, None, &mut fake).is_none());
        assert_eq!(fake.reads, 1);
    }
}

fn config_dir() -> PathBuf {
    std::env::var_os("RELAY_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("org", "Relay", "Relay")
                .map(|dirs| dirs.config_dir().to_path_buf())
        })
        .unwrap_or_else(|| PathBuf::from("data"))
}

/// The session to open first: a remembered community when "Remember my login"
/// is on, or a kept guest place (which has no password to sign in with).
fn start(preferences: Option<&serde_json::Map<String, serde_json::Value>>) -> Start {
    // Smoke runs supply credentials through the environment, like the egui
    // app. The password is never saved.
    if let (Ok(url), Ok(username), Ok(password)) = (
        std::env::var("RELAY_TEST_SERVER"),
        std::env::var("RELAY_TEST_USERNAME"),
        std::env::var("RELAY_TEST_PASSWORD"),
    ) {
        return Start::Password {
            url,
            username,
            password,
        };
    }
    start_from_preferences(preferences)
}

fn start_from_preferences(
    preferences: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Start {
    let Some(preferences) = preferences else {
        return Start::Nothing;
    };
    let remember = preferences
        .get("remember_session")
        .and_then(|value| value.as_bool())
        .unwrap_or(true);
    let last_url = preferences
        .get("server")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let communities: Vec<crate::community::SavedCommunity> = preferences
        .get("communities")
        .cloned()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    if remember && !last_url.is_empty() {
        if let Some(entry) = communities.iter().find(|entry| entry.url == last_url) {
            return Start::Resume {
                url: entry.url.clone(),
                expected_server_id: Some(entry.server_id.clone()).filter(|id| !id.is_empty()),
            };
        }
    }
    // A guest place has no password, so Relay always brings it back at start
    // even when "Remember my login" is off or another server was last open.
    if let Some((url, expected_server_id)) = crate::guest_join::resume_at_start(
        crate::guest_join::StartFacts {
            account_service: true,
            relay_identity_saved: false,
            remember,
        },
        last_url,
        &communities,
    ) {
        return Start::Resume {
            url,
            expected_server_id,
        };
    }
    Start::Nothing
}

/// True on a brand-new profile (no saved servers, no chosen name, no account):
/// the very first start may read a Relay invitation the download page copied.
fn is_fresh_profile(preferences: Option<&serde_json::Map<String, serde_json::Value>>) -> bool {
    let Some(preferences) = preferences else {
        return true;
    };
    let empty_str = |key: &str| {
        preferences
            .get(key)
            .and_then(|value| value.as_str())
            .is_none_or(|text| text.trim().is_empty())
    };
    let no_communities = preferences
        .get("communities")
        .and_then(|value| value.as_array())
        .is_none_or(|list| list.is_empty());
    let no_identity = preferences
        .get("last_relay_identity")
        .is_none_or(|value| value.is_null());
    no_communities
        && empty_str("server")
        && empty_str("profile_name")
        && empty_str("username")
        && no_identity
}

fn first_start_link(
    has_initial: bool,
    skip_clipboard: bool,
    preferences: Option<&serde_json::Map<String, serde_json::Value>>,
    clipboard: &mut dyn crate::invitation_clipboard::ClipboardSource,
) -> Option<String> {
    if has_initial || skip_clipboard {
        return None;
    }
    crate::invitation_clipboard::first_start_invitation(is_fresh_profile(preferences), clipboard)
        .map(|invitation| invitation.link())
}

// Default to visible for loopback runs without a native window.
static VIDEO_VISIBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

#[cfg(all(windows, feature = "native-rtc"))]
pub(crate) fn video_visible() -> bool {
    VIDEO_VISIBLE.load(std::sync::atomic::Ordering::Relaxed)
}

static TRAY_AVAILABLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CLOSE_TO_TRAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static UNREAD_COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn tray_available() -> bool {
    TRAY_AVAILABLE.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn set_close_to_tray(enabled: bool) {
    CLOSE_TO_TRAY.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn set_unread(count: u64) {
    let prev = UNREAD_COUNT.swap(count, std::sync::atomic::Ordering::Relaxed);
    if prev != count {
        #[cfg(windows)]
        window::request_repaint();
    }
}

/// What the bridge sends to the page outside of HTTP answers.
#[cfg(any(windows, feature = "web-ui-loopback"))]
enum PageOut {
    /// A gateway text frame for one of the page's connections.
    WsText { conn: u64, text: String },
    WsClose {
        conn: u64,
        code: u16,
        reason: String,
    },
    /// A `relay.invoke` result or event, as JSON text.
    Deliver(String),
}

/// One message the page posted on its host channel (`window.ipc`): gateway
/// traffic from `web_shell_init.js`, or a `relay.invoke` call. `send` passes
/// an event to the bridge; `out` carries what comes back for the page.
#[cfg(any(windows, feature = "web-ui-loopback"))]
fn page_message(
    send: &dyn Fn(HostEvent) -> bool,
    out: std::sync::Arc<dyn Fn(PageOut) + Send + Sync>,
    text: &str,
) {
    use base64::Engine as _;
    let Ok(message) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    let conn = message.get("conn").and_then(|value| value.as_u64());
    match (message.get("op").and_then(|value| value.as_str()), conn) {
        (Some("page.up"), _) => crate::page_watch::report(crate::page_watch::Event::Up),
        (Some("page.down"), _) => {
            log_line!("page", "the interface is gone from the window");
            crate::page_watch::report(crate::page_watch::Event::Down);
        }
        (Some("page.error"), _) => {
            let part = |key: &str| message.get(key).and_then(|value| value.as_str()).unwrap_or_default();
            crate::client_log::page_error(part("kind"), part("message"), part("source"));
            crate::page_watch::report(crate::page_watch::Event::Fault);
        }
        (Some("ws.reset"), _) => {
            crate::page_watch::report(crate::page_watch::Event::Loading);
            send(HostEvent::WsReset);
        }
        (Some("ws.open"), Some(conn)) => {
            let sink = Box::new(move |frame: crate::fluxer_bridge::WsOut| {
                out(match frame {
                    crate::fluxer_bridge::WsOut::Text(text) => PageOut::WsText { conn, text },
                    crate::fluxer_bridge::WsOut::Close { code, reason } => {
                        PageOut::WsClose { conn, code, reason }
                    }
                })
            });
            send(HostEvent::WsOpen { conn, sink });
        }
        (Some("ws.text"), Some(conn)) => {
            if let Some(text) = message.get("text").and_then(|value| value.as_str()) {
                send(HostEvent::WsText {
                    conn,
                    text: text.to_owned(),
                });
            }
        }
        (Some("ws.binary"), Some(conn)) => {
            let bytes = message
                .get("data")
                .and_then(|value| value.as_str())
                .and_then(|data| base64::engine::general_purpose::STANDARD.decode(data).ok());
            if let Some(bytes) = bytes {
                send(HostEvent::WsBinary { conn, bytes });
            }
        }
        (Some("ws.close"), Some(conn)) => {
            send(HostEvent::WsClosed { conn });
        }
        (Some("relay.invoke"), _) => {
            send(HostEvent::Invoke {
                json: text.to_owned(),
            });
        }
        _ => {}
    }
}

/// The script every page of the new interface starts with.
#[cfg(any(windows, feature = "web-ui-loopback"))]
const INIT_SCRIPT: &str = concat!(include_str!("web_shell_init.js"), "\n", include_str!("page_health.js"), "\n", include_str!("direct_threads.js"));

pub(crate) fn run(launch: crate::invitation_launch::Launch, previous: crate::client_log::Previous) -> i32 {
    let quiet = std::env::args().any(|arg| arg == "--background")
        || (cfg!(feature = "web-ui-proof") && std::env::var_os("RELAY_WEB_PROOF_PORT").is_some());
    let options = match options() {
        Ok(options) => options,
        Err(error) => {
            show_native_link_dialog(
                "Relay — Interface files missing",
                &format!(
                    "{error}\n\nReinstall Relay to restore its interface files.\n\nOpen the Relay download page now?"
                ),
                DOWNLOAD_PAGE_URL,
                quiet || std::env::args().any(|arg| arg == "--loopback"),
            );
            return 2;
        }
    };
    crate::client_log::trace("client open");
    let config = config_dir();
    if let Err(error) = std::fs::create_dir_all(&config) {
        crate::start_problem::fatal(&format!("It cannot use its data folder: {error}"));
    }
    migrate_from_classic(&config);
    crate::window_choice::open(&config, options.client.read(crate::window_choice::PAGE).is_some());
    let (events, inbox) = mpsc::channel::<HostEvent>();
    let wake = {
        let events = std::sync::Mutex::new(events.clone());
        move || {
            if let Ok(events) = events.lock() {
                let _ = events.send(HostEvent::Wake);
            }
        }
    };
    let preferences = crate::preferences_file::read_or_none(&config.join("preferences.json"));
    set_close_to_tray(preferences.as_ref()
        .and_then(|prefs| prefs.get("close_to_tray")?.as_bool()).unwrap_or(true));
    let start = start(preferences.as_ref());
    // The link Relay was started with waits in the queue until the bridge
    // and the page are up. On a brand-new profile with no link on the command
    // line, check the clipboard once for an invitation from the download page.
    if let Some(invitation) = &launch.initial {
        let _ = events.send(HostEvent::Invitation {
            link: invitation.link(),
        });
    } else {
        let smoke = matches!(start, Start::Password { .. });
        let proof = cfg!(feature = "web-ui-proof") && std::env::var_os("RELAY_WEB_PROOF_PORT").is_some();
        let mut clipboard = crate::invitation_clipboard::SystemClipboard;
        if let Some(link) = first_start_link(false, smoke || proof, preferences.as_ref(), &mut clipboard) {
            let _ = events.send(HostEvent::Invitation { link });
        }
    }
    drop(preferences);
    crate::client_log::trace("shell ready");
    match options.loopback {
        #[cfg(feature = "web-ui-loopback")]
        Some(port) => {
            let origin = format!("http://127.0.0.1:{port}");
            let shared = loopback::shared(port, options.client.clone(), events);
            shared.look_after_the_new_window();
            let host = Host {
                gateway: format!("ws://127.0.0.1:{port}/gateway"),
                origin: origin.clone(),
                deliver: Box::new({
                    let shared = shared.clone();
                    move |json| shared.to_page(PageOut::Deliver(json))
                }),
                // With a stand-in vault, a restart is like the real window's.
                token: std::env::var_os("RELAY_DEV_VAULT").map(|_| saved_page_token(&config)),
                // Nothing to close: the process ends when the bridge does.
                close: Box::new(|| {}),
                show: Box::new(|| {}),
            };
            let server = std::thread::spawn(move || loopback::serve(port, shared));
            let result = fluxer_bridge::run(inbox, wake, host, &config, start);
            drop(server);
            match result {
                Ok(()) => 0,
                Err(error) => {
                    eprintln!("{error}");
                    1
                }
            }
        }
        #[cfg(not(feature = "web-ui-loopback"))]
        Some(_) => {
            eprintln!("This build of Relay cannot serve its interface to a browser.");
            2
        }
        #[cfg(windows)]
        None => window::run(
            options.client,
            config,
            events,
            inbox,
            wake,
            start,
            launch.inbox,
            previous,
        ),
        #[cfg(not(windows))]
        None => {
            let _ = (inbox, wake, start, config, events, previous);
            eprintln!("The Relay window needs Windows. Use --loopback in a developer build.");
            2
        }
    }
}

/// The page's token is kept between runs so the page stays signed in. It
/// opens nothing by itself: only this window's own origin accepts it, and no
/// port listens.
#[cfg(any(windows, feature = "web-ui-loopback"))]
fn saved_page_token(config: &std::path::Path) -> String {
    let path = config.join("web-page-token");
    if let Ok(saved) = std::fs::read_to_string(&path) {
        let saved = saved.trim();
        if saved.len() == 32 && saved.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return saved.to_owned();
        }
    }
    let token = uuid::Uuid::new_v4().simple().to_string();
    if let Err(error) = std::fs::write(&path, &token) {
        log_line!("window", "cannot save the page token: {error}");
    }
    token
}

// For the areas (voice hands video frames to the WebView); no caller yet.
#[cfg(windows)]
#[allow(unused_imports)]
pub(crate) use window::with_webview;

#[cfg(windows)]
mod window {
    //! The window: an eframe window whose whole client area is one WebView2
    //! surface. The page's requests arrive through a custom protocol (shown
    //! to the page as `http://relay.localhost`), its gateway frames through
    //! the IPC channel. No port is opened.

    use super::{page_message, Client, PageOut, INIT_SCRIPT};
    use crate::fluxer_bridge::{self, Host, HostEvent, HttpReply, Start};
    use crate::page_watch::{self, Next, UpdateStep, Watch};
    use eframe::egui;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle, WindowHandle};
    use relay_fluxer_bridge::rest;
    use std::borrow::Cow;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex, OnceLock};
    use std::time::{Duration, Instant};
    use windows::Win32::{
        Foundation::{HWND, RECT},
        UI::WindowsAndMessaging::GetClientRect,
    };
    use wry::dpi::{PhysicalPosition, PhysicalSize};
    use wry::http::{header::CONTENT_TYPE, Response};
    use wry::WebViewBuilderExtWindows;

    /// What the page sees as its origin. wry maps the `relay` scheme to it.
    const ORIGIN: &str = "http://relay.localhost";
    const SCHEME: &str = "relay";

    /// Where the interface starts. wry maps `relay://` only for a new surface,
    /// not for `load_url`, so this is the address the page itself has. At `/`
    /// the page only sends itself on to this one, which loads it a second time.
    const HOME: &str = "http://relay.localhost/channels/@me";

    /// The page never leaves its own origin.
    fn own_address(address: &str) -> bool {
        address == ORIGIN || address.strip_prefix(ORIGIN).is_some_and(|rest| rest.starts_with('/'))
    }

    #[test]
    fn the_interface_can_be_loaded_again() {
        // A refused address leaves the empty or crashed page where it is.
        assert!(own_address(HOME));
        assert!(own_address("http://relay.localhost/"));
        assert!(own_address(ORIGIN));
        assert!(!own_address("relay://localhost/"));
        assert!(!own_address("http://relay.localhost.example/"));
        assert!(!own_address("https://example.com/"));
    }

    struct Parent(raw_window_handle::Win32WindowHandle);
    impl HasWindowHandle for Parent {
        fn window_handle(&self) -> Result<WindowHandle<'_>, raw_window_handle::HandleError> {
            // Captured from this app's CreationContext and kept on its UI thread.
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(self.0)) })
        }
    }

    type Events = Arc<Mutex<mpsc::Sender<HostEvent>>>;

    /// Test runs only (feature `web-ui-proof`, never in a shipped build): with
    /// `RELAY_WEB_PROOF_PORT` set, the window stays off the desktop and the
    /// WebView answers the DevTools protocol on that loopback port, so a
    /// script can take pictures of it without disturbing whoever uses the PC.
    fn proof_port() -> Option<u16> {
        if cfg!(feature = "web-ui-proof") {
            std::env::var("RELAY_WEB_PROOF_PORT").ok()?.parse().ok()
        } else {
            None
        }
    }

    /// DWM never composites a cloaked window to the desktop or the taskbar.
    fn cloak(parent: &raw_window_handle::Win32WindowHandle) {
        use windows::Win32::{
            Foundation::BOOL,
            Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK},
            UI::WindowsAndMessaging::{
                GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE,
            },
        };
        let cloak = BOOL::from(true);
        unsafe {
            let _ = DwmSetWindowAttribute(
                HWND(parent.hwnd.get() as *mut _),
                DWMWA_CLOAK,
                (&cloak as *const BOOL).cast(),
                std::mem::size_of::<BOOL>() as u32,
            );
            // A cloaked window can still be activated and would then swallow
            // the typing of whoever uses the PC.
            let window = HWND(parent.hwnd.get() as *mut _);
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
            SetWindowLongPtrW(window, GWL_EXSTYLE, style | WS_EX_NOACTIVATE.0 as isize);
        }
    }

    /// Work that needs the WebView itself, done on the UI thread.
    pub(crate) type ViewTask = Box<dyn FnOnce(&wry::WebView) + Send + 'static>;

    static VIEW_TASKS: OnceLock<Mutex<(mpsc::Sender<ViewTask>, egui::Context)>> = OnceLock::new();

    /// Runs `run` with the window's WebView on the UI thread at its next turn.
    /// Callable from any thread. The work is dropped quietly when there is no
    /// window (not opened yet, failed to open, or closed).
    #[allow(dead_code)]
    pub(crate) fn with_webview(run: ViewTask) {
        let Some(tasks) = VIEW_TASKS.get() else {
            return;
        };
        if let Ok(tasks) = tasks.lock() {
            if tasks.0.send(run).is_ok() {
                tasks.1.request_repaint();
            }
        }
    }

    pub(super) fn request_repaint() {
        if let Some(tasks) = VIEW_TASKS.get() {
            if let Ok(tasks) = tasks.lock() {
                tasks.1.request_repaint();
            }
        }
    }

    fn send(events: &Events, event: HostEvent) -> bool {
        events
            .lock()
            .map(|events| events.send(event).is_ok())
            .unwrap_or(false)
    }

    /// Game controllers, HID, USB, serial, Bluetooth and MIDI are off for
    /// the page. Chromium starts reading every controller as soon as a page
    /// asks for gamepads, and Relay must never touch other devices.
    const PERMISSIONS_POLICY: &str =
        "gamepad=(), hid=(), usb=(), serial=(), bluetooth=(), midi=()";

    fn answer(status: u16, content_type: &str, body: Vec<u8>) -> Response<Cow<'static, [u8]>> {
        answer_cached(status, content_type, body, "no-store")
    }

    fn answer_cached(
        status: u16,
        content_type: &str,
        body: Vec<u8>,
        cache: &'static str,
    ) -> Response<Cow<'static, [u8]>> {
        Response::builder()
            .status(status)
            .header(CONTENT_TYPE, content_type)
            .header("Cache-Control", cache)
            // The window never talks to game controllers or other devices
            // (see web_shell_init.js); the browser enforces it too.
            .header("Permissions-Policy", PERMISSIONS_POLICY)
            .body(Cow::Owned(body))
            .unwrap_or_else(|_| Response::new(Cow::Borrowed(&[][..])))
    }

    /// One request of the page: ask the bridge, then read a file or send JSON.
    fn serve(
        events: &Events,
        client: Client,
        request: wry::http::Request<Vec<u8>>,
        responder: wry::RequestAsyncResponder,
    ) {
        let method = request.method().as_str().to_owned();
        let path_and_query = request
            .uri()
            .path_and_query()
            .map(|value| value.as_str().to_owned())
            .unwrap_or_else(|| "/".to_owned());
        let traced = path_and_query.clone();
        crate::client_log::trace(&format!("asked {traced}"));
        let reply: Box<dyn FnOnce(HttpReply) + Send> = Box::new(move |reply: HttpReply| { crate::client_log::trace(&format!("bridge answers {traced}")); match reply {
            // Files are read off the bridge thread so a large one cannot hold
            // up the gateway.
            HttpReply::File(path) => {
                std::thread::spawn(move || {
                    responder.respond(match client.read(&path) {
                        Some(bytes) => answer_cached(
                            200,
                            rest::content_type(&path),
                            bytes,
                            super::cache_control(&path),
                        ),
                        None => answer(404, "text/plain; charset=utf-8", Vec::new()),
                    });
                });
            }
            HttpReply::Page => {
                std::thread::spawn(move || {
                    let page = client.page(); crate::client_log::trace("page read");
                    responder.respond(match page {
                        Some(html) => answer(
                            200,
                            "text/html; charset=utf-8",
                            rest::page(&html, ORIGIN, "relay").into_bytes(),
                        ),
                        None => answer(404, "text/plain; charset=utf-8", Vec::new()),
                    });
                });
            }
            HttpReply::Json(response) => {
                let body = if response.body.is_null() {
                    Vec::new()
                } else {
                    response.body.to_string().into_bytes()
                };
                responder.respond(answer(response.status, "application/json", body));
            }
            HttpReply::Bytes(mut media) => {
                let body = std::mem::take(&mut *media.bytes);
                let mut response = answer(media.status, &media.content_type, body);
                response.headers_mut().insert(
                    "X-Content-Type-Options",
                    wry::http::HeaderValue::from_static("nosniff"),
                );
                responder.respond(response);
            }
        }});
        if let Some(file) = super::file_asked_for(&method, &path_and_query) {
            return reply(file);
        }
        // If the bridge is gone the closure is dropped with the event and the
        // page's request fails, which is all that can be done then.
        send(
            events,
            HostEvent::Http {
                method,
                path_and_query,
                body: request.into_body(),
                reply,
            },
        );
    }

    fn script(out: PageOut) -> String {
        match out {
            PageOut::WsText { conn, text } => format!(
                "window.__relayWs.text({conn},{})",
                serde_json::Value::String(text)
            ),
            PageOut::WsClose { conn, code, reason } => format!(
                "window.__relayWs.close({conn},{code},{})",
                serde_json::Value::String(reason)
            ),
            PageOut::Deliver(json) => {
                format!("window.__relayHost&&window.__relayHost.deliver({json})")
            }
        }
    }

    struct App {
        parent: Parent,
        context: wry::WebContext,
        view: Option<wry::WebView>,
        /// Watches that the interface is on screen.
        watch: Watch,
        /// When the new window last did not answer.
        hung: Option<Instant>,
        /// Set when the person chose the other window.
        other_window: Arc<AtomicBool>,
        /// The recovery screen is shown instead of the interface, and why.
        trouble: Option<Trouble>,
        /// When to try to open the browser surface again, and how often it
        /// has failed in a row.
        retry: Option<(Instant, u32)>,
        /// Why the bridge ended, if it did.
        bridge_down: Arc<Mutex<Option<String>>>,
        client: Client,
        events: Events,
        scripts: mpsc::Receiver<String>,
        script_sender: mpsc::Sender<String>,
        view_tasks: mpsc::Receiver<ViewTask>,
        bounds: Option<(u32, u32)>,
        focused: bool,
        /// The notification area icon. Absent in a hidden test run.
        tray: Option<crate::tray::Tray>,
        /// Unread count overlay on Relay's taskbar button.
        taskbar: Option<crate::taskbar_badge::Taskbar>,
        /// Set by the bridge: bring the window to the front.
        show: Arc<AtomicBool>,
        /// Set by the bridge: Relay is ending, so a close is a real close.
        ending: Arc<AtomicBool>,
        /// Where the window's size is remembered, and the size to remember.
        placement_file: PathBuf,
        placement: Placement,
        /// What a second start of Relay hands over: come forward, or open an
        /// invitation link.
        links: Option<crate::single_instance::Inbox>,
        /// Kept for as long as the window lives; see where it is bound.
        _native_wake: Option<crate::native_invitation_wake::WindowWake>,
    }

    /// Why the recovery screen is shown.
    #[derive(Clone, Debug)]
    enum Trouble {
        /// The interface did not appear.
        Silent,
        /// The browser surface could not be made.
        View(String),
        /// The bridge between the interface and Relay's core ended.
        Bridge(String),
        /// The last starts ended before the interface was up.
        Crashes,
    }

    /// Says that the next start begins with an empty browser profile.
    const RESET_PROFILE: &str = "web-profile-reset";

    /// Moves the browser profile aside when the recovery screen asked for it.
    /// One old copy is kept: it holds the page's unsent drafts.
    fn reset_profile(config: &std::path::Path, profile: &std::path::Path) {
        let asked = config.join(RESET_PROFILE);
        if !asked.exists() {
            return;
        }
        let old = config.join("web-profile-old");
        let _ = std::fs::remove_dir_all(&old);
        // The old browser needs a moment to let go of its files.
        for _ in 0..20 {
            if !profile.exists() || std::fs::rename(profile, &old).is_ok() {
                log_line!("window", "starting with a fresh interface");
                let _ = std::fs::remove_file(&asked);
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        log_line!("window", "the old interface data is in use; starting with it");
        let _ = std::fs::remove_file(&asked);
    }

    /// Starts a new Relay that waits until this one has ended.
    fn restart_relay() -> bool {
        use std::os::windows::process::CommandExt;
        use windows::Win32::{
            Foundation::FILETIME,
            System::Threading::{GetCurrentProcess, GetProcessTimes},
        };
        let mut times = [FILETIME::default(); 4];
        let [creation, exit, kernel, user] = &mut times;
        if unsafe { GetProcessTimes(GetCurrentProcess(), creation, exit, kernel, user) }.is_err() {
            return false;
        }
        let identity = format!(
            "--wait-for-installer={}-{}-{}",
            std::process::id(),
            creation.dwLowDateTime,
            creation.dwHighDateTime
        );
        // Keep an isolated profile isolated.
        let started = std::env::current_exe().and_then(|program| {
            std::process::Command::new(program)
                .args(std::env::args_os().skip(1).filter(|arg| {
                    let arg = arg.to_string_lossy();
                    !arg.starts_with("--wait-for-installer=") && arg != "--start-in-tray" && !arg.starts_with("relay:")
                }))
                .arg(identity)
                .creation_flags(0x0800_0000)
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

    pub(crate) fn open_log_folder() -> bool {
        use std::os::windows::ffi::OsStrExt;
        use windows::{
            core::{w, PCWSTR},
            Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        };
        let Some(folder) = crate::client_log::folder() else {
            return false;
        };
        let folder: Vec<u16> = folder.as_os_str().encode_wide().chain(Some(0)).collect();
        let result = unsafe {
            ShellExecuteW(None, w!("open"), PCWSTR(folder.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
        };
        result.0 as isize > 32
    }

    #[derive(Clone, Copy)]
    enum BrowserFault {
        /// The browser process ended: the surface is dead.
        Browser,
        /// Only the page's process ended: loading it again is enough.
        Page,
        /// The page does not answer. Said again every few seconds.
        Hangs,
    }

    static BROWSER_FAULTS: Mutex<Vec<BrowserFault>> = Mutex::new(Vec::new());

    fn take_browser_faults() -> Vec<BrowserFault> {
        BROWSER_FAULTS.lock().map(|mut faults| std::mem::take(&mut *faults)).unwrap_or_default()
    }

    fn runtime_installed() -> bool {
        use webview2_com::{take_pwstr, Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString};
        let mut version = windows_core_wv::PWSTR::null();
        let found = unsafe {
            GetAvailableCoreWebView2BrowserVersionString(windows_core_wv::PCWSTR::null(), &mut version)
        };
        // An empty answer also means that there is none.
        found.is_ok() && !take_pwstr(version).is_empty()
    }

    /// WebView2 tells when one of its processes ended. It repairs the others
    /// itself; without the page's or the browser's the window stays empty.
    fn watch_browser(view: &wry::WebView, wake: egui::Context) {
        use webview2_com::{
            Microsoft::Web::WebView2::Win32::{
                COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
            },
            ProcessFailedEventHandler,
        };
        use wry::WebViewExtWindows;
        let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(args) = args {
                unsafe { args.ProcessFailedKind(&mut kind)? };
            }
            log_line!("window", "a browser process failed (kind {})", kind.0);
            let fault = if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                BrowserFault::Browser
            } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                BrowserFault::Page
            } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE {
                BrowserFault::Hangs
            } else {
                return Ok(());
            };
            if let Ok(mut faults) = BROWSER_FAULTS.lock() {
                faults.push(fault);
            }
            wake.request_repaint();
            Ok(())
        }));
        let mut token = 0;
        if let Err(error) = unsafe { view.webview().add_ProcessFailed(&handler, &mut token) } {
            log_line!("window", "browser faults cannot be watched: {error}");
        }
    }

    /// The window's size between runs. The position is left to Windows, so a
    /// screen that is gone cannot leave the window out of sight.
    #[derive(Clone, Copy, PartialEq)]
    struct Placement {
        width: f32,
        height: f32,
        maximized: bool,
    }

    impl Placement {
        const DEFAULT: Self = Self {
            width: 1280.0,
            height: 800.0,
            maximized: false,
        };

        fn read(file: &std::path::Path) -> Self {
            let saved = std::fs::read(file)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
            let Some(saved) = saved else {
                return Self::DEFAULT;
            };
            let side = |key: &str, least: f32, fallback: f32| {
                saved
                    .get(key)
                    .and_then(|value| value.as_f64())
                    .map(|value| value as f32)
                    .filter(|value| value.is_finite() && *value >= least && *value <= 16_000.0)
                    .unwrap_or(fallback)
            };
            Self {
                width: side("width", MIN_SIZE[0], Self::DEFAULT.width),
                height: side("height", MIN_SIZE[1], Self::DEFAULT.height),
                maximized: saved.get("maximized").and_then(|value| value.as_bool()) == Some(true),
            }
        }

        fn write(&self, file: &std::path::Path) {
            let json = serde_json::json!({
                "width": self.width, "height": self.height, "maximized": self.maximized
            });
            let _ = std::fs::write(file, json.to_string());
        }
    }

    const MIN_SIZE: [f32; 2] = [940.0, 500.0];

    impl App {
        fn open(&mut self, ctx: &egui::Context) -> Result<wry::WebView, String> {
            let protocol_events = self.events.clone();
            let client = self.client.clone();
            let ipc_events = self.events.clone();
            let scripts = Mutex::new(self.script_sender.clone());
            let repaint = ctx.clone();
            let page_out: Arc<dyn Fn(PageOut) + Send + Sync> = Arc::new(move |out| {
                if let Ok(scripts) = scripts.lock() {
                    let _ = scripts.send(script(out));
                }
                repaint.request_repaint();
            });
            let links = ctx.clone();
            wry::WebViewBuilder::new_with_web_context(&mut self.context)
                .with_asynchronous_custom_protocol(
                    SCHEME.to_owned(),
                    move |_, request, responder| {
                        serve(&protocol_events, client.clone(), request, responder);
                    },
                )
                .with_https_scheme(false)
                .with_initialization_script(INIT_SCRIPT)
                .with_ipc_handler(move |request| {
                    let events = ipc_events.clone();
                    page_message(
                        &move |event| send(&events, event),
                        page_out.clone(),
                        request.body(),
                    )
                })
                .with_url(HOME)
                // Keep the runtime's security defaults.
                // English whatever the PC's language: Relay's own texts are
                // English, and before sign-in the page picks its language
                // from the browser. en-GB gives a 24-hour clock and day-month
                // dates.
                .with_additional_browser_args(proof_port().map_or_else(
                    || "--lang=en-GB".to_owned(),
                    |port| format!("--remote-debugging-port={port} --lang=en-GB"),
                ))
                .with_devtools(cfg!(debug_assertions))
                .with_general_autofill_enabled(false)
                .with_autoplay(true)
                .with_background_color((17, 18, 20, 255))
                .with_bounds(wry::Rect {
                    position: PhysicalPosition::new(0, 0).into(),
                    size: PhysicalSize::new(1, 1).into(),
                })
                // Web links open in the person's browser.
                .with_navigation_handler(|address| own_address(&address))
                .with_new_window_req_handler(move |address, _| {
                    if address.starts_with("https://") || address.starts_with("http://") {
                        links.open_url(egui::OpenUrl::new_tab(address));
                        // The link opens at the window's next frame: ask for it now.
                        links.request_repaint();
                    }
                    wry::NewWindowResponse::Deny
                })
                .with_download_started_handler(|_, _| false)
                // Microphone, camera and screen capture run in Rust.
                .with_permission_handler(|_| wry::PermissionResponse::Deny)
                .build_as_child(&self.parent)
                .map_err(|error| format!("Relay could not open its interface: {error}"))
        }

        /// Opens the browser surface, watches it, and brings it back.
        fn look_after(&mut self, ctx: &egui::Context) {
            let now = Instant::now();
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
            for fault in take_browser_faults() {
                match fault {
                    // The surface is dead with its browser: make a new one.
                    BrowserFault::Browser => self.view = None,
                    BrowserFault::Page => {}
                    BrowserFault::Hangs => {
                        // Long work can do that once.
                        let again = self.hung.replace(now).is_some_and(|last| now.saturating_duration_since(last) < Duration::from_secs(30));
                        if again {
                            self.go_back("it does not answer");
                        }
                        continue;
                    }
                }
                if self.trouble.is_some() {
                    continue;
                }
                match self.watch.reload(now) {
                    Next::Recover => self.show_trouble(Trouble::Silent),
                    Next::GoBack => self.go_back("its browser process ended"),
                    _ => self.load_again(),
                }
            }
            if self.trouble.is_some() {
                ctx.request_repaint_after(Duration::from_millis(500));
                return;
            }
            if self.view.is_none() {
                if let Some((at, _)) = self.retry {
                    if now < at {
                        ctx.request_repaint_after(at - now);
                        return;
                    }
                }
                crate::client_log::trace("open view");
                let opened = self.open(ctx);
                crate::client_log::trace("view opened");
                match opened {
                    Ok(view) => {
                        watch_browser(&view, ctx.clone());
                        self.view = Some(view);
                        self.bounds = None;
                        self.retry = None;
                    }
                    Err(error) => self.not_opened(ctx, error),
                }
                return;
            }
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
            if !self.watch.up() {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }

        fn not_opened(&mut self, ctx: &egui::Context, error: String) {
            log_line!("window", "{error}");
            if !runtime_installed() {
                super::show_native_link_dialog(
                    "Relay — Microsoft Edge WebView2 required",
                    "Relay needs Microsoft Edge WebView2, which is missing on this PC. Install it, then start Relay again.\n\nOpen Microsoft's WebView2 download page now?",
                    super::WEBVIEW2_DOWNLOAD_URL,
                    proof_port().is_some(),
                );
                self.ending.store(true, Ordering::SeqCst);
                self.trouble = Some(Trouble::View(error));
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            // The browser of an earlier Relay can hold the profile for some
            // seconds while it closes, and Windows replaces the runtime when
            // it updates it.
            let tries = self.retry.map_or(0, |(_, tries)| tries) + 1;
            if tries >= 8 {
                self.show_trouble(Trouble::View(error));
                return;
            }
            let pause = Duration::from_millis(500 * u64::from(tries));
            self.retry = Some((Instant::now() + pause, tries));
            ctx.request_repaint_after(pause);
        }

        /// A new surface: one that hangs would not load another page.
        fn start_over(&mut self) {
            self.view = None;
            self.retry = None;
            self.hung = None;
            self.trouble = None;
            self.watch.again();
        }

        /// The new window does not work on this PC: show the previous one.
        fn go_back(&mut self, why: &str) {
            if crate::window_choice::give_up(why) {
                self.start_over();
                self.watch.shows(false);
            }
        }

        fn load_again(&mut self) {
            let loaded = self.view.as_ref().is_some_and(|view| view.load_url(HOME).is_ok());
            if !loaded {
                self.view = None;
                self.retry = None;
            }
        }

        fn show_trouble(&mut self, trouble: Trouble) {
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            self.trouble = Some(trouble);
            // A fixed Relay may already be out: fetch it, but let the person
            // decide when to install it.
            send(&self.events, HostEvent::Update { install: false });
        }

        fn hide_trouble(&mut self) {
            self.trouble = None;
            if let Some(view) = &self.view {
                let _ = view.set_visible(true);
            }
        }

        /// Shown in place of the interface, and drawn without it.
        fn recovery(&mut self, ui: &mut egui::Ui, trouble: &Trouble) {
            let (title, text) = match trouble {
                Trouble::Silent => (
                    "Relay's interface did not start",
                    "Relay is running, but its window stays empty. Try again first. If that does not help, a newer Relay may already have the fix.".to_owned(),
                ),
                Trouble::View(error) => (
                    "Relay's interface could not be opened",
                    format!("Try again in a moment. If it keeps happening, restart the PC.\n\n({error})"),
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
            let mut again = false;
            let mut restart = false;
            let mut clean = false;
            let mut update = false;
            let mut previous = false;
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(520.0);
                    ui.add_space((ui.available_height() * 0.22).max(24.0));
                    let white = egui::Color32::WHITE;
                    let grey = egui::Color32::from_gray(190);
                    ui.label(egui::RichText::new(title).size(24.0).strong().color(white));
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new(text).size(15.0).color(grey));
                    ui.add_space(20.0);
                    let button = |ui: &mut egui::Ui, text: String, main: bool| {
                        let fill = if main { egui::Color32::from_rgb(70, 92, 220) } else { egui::Color32::from_gray(52) };
                        let button = egui::Button::new(egui::RichText::new(text).size(15.0).color(white))
                            .fill(fill)
                            .rounding(6.0)
                            .min_size(egui::vec2(320.0, 38.0));
                        let clicked = ui.add(button).clicked();
                        ui.add_space(8.0);
                        clicked
                    };
                    match trouble {
                        Trouble::Bridge(_) => restart = button(ui, "Restart Relay".into(), true),
                        Trouble::Crashes => again = button(ui, "Open Relay".into(), true),
                        _ => again = button(ui, "Try again".into(), true),
                    }
                    // Without the bridge nobody fetches an update.
                    if !matches!(trouble, Trouble::Bridge(_)) {
                        match page_watch::update_step() {
                            UpdateStep::None => {}
                            UpdateStep::Check => update = button(ui, "Look for a newer Relay".into(), false),
                            UpdateStep::Newest => {
                                ui.label(egui::RichText::new("This is the newest Relay.").color(grey));
                                ui.add_space(8.0);
                            }
                            UpdateStep::Working(text) => {
                                ui.label(egui::RichText::new(text).color(grey));
                                ui.add_space(8.0);
                            }
                            UpdateStep::Download(version) => {
                                update = button(ui, format!("Fetch Relay {version}"), false);
                            }
                            UpdateStep::Install(version) => {
                                update = button(ui, format!("Install Relay {version} and restart"), true);
                            }
                            UpdateStep::Failed(problem) => {
                                ui.label(egui::RichText::new(problem).color(grey));
                                ui.add_space(8.0);
                                update = button(ui, "Look for a newer Relay".into(), false);
                            }
                        }
                    }
                    if matches!(trouble, Trouble::Silent | Trouble::View(_)) {
                        clean = button(ui, "Restart with a fresh interface".into(), false);
                        ui.label(egui::RichText::new("Signs this window in again and forgets unsent drafts. Messages, keys and settings are kept.").size(12.0).color(grey));
                        ui.add_space(8.0);
                    }
                    if !matches!(trouble, Trouble::Bridge(_)) && crate::window_choice::new_window() {
                        previous = button(ui, "Use the previous window".into(), false);
                    }
                    if button(ui, "Get Relay from the download page".into(), false) {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(super::DOWNLOAD_PAGE_URL));
                    }
                    if button(ui, "Open the log folder".into(), false) {
                        open_log_folder();
                    }
                });
            });
            if update {
                send(&self.events, HostEvent::Update { install: true });
            }
            if previous {
                crate::window_choice::choose(false);
            }
            if again {
                log_line!("window", "the person tries again");
                self.watch.again();
                self.retry = None;
                self.hide_trouble();
                if self.view.is_some() {
                    self.load_again();
                }
            }
            if clean {
                let asked = self.placement_file.with_file_name(RESET_PROFILE);
                if let Err(error) = std::fs::write(&asked, b"") {
                    log_line!("window", "the fresh interface could not be prepared: {error}");
                }
            }
            if (restart || clean) && restart_relay() {
                self.ending.store(true, Ordering::SeqCst);
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        fn fill_window(&mut self) {
            let Some(view) = &self.view else { return };
            let mut client = RECT::default();
            if unsafe { GetClientRect(HWND(self.parent.0.hwnd.get() as *mut _), &mut client) }
                .is_err()
            {
                return;
            }
            let size = (
                (client.right - client.left).max(1) as u32,
                (client.bottom - client.top).max(1) as u32,
            );
            if self.bounds != Some(size)
                && view
                    .set_bounds(wry::Rect {
                        position: PhysicalPosition::new(0, 0).into(),
                        size: PhysicalSize::new(size.0, size.1).into(),
                    })
                    .is_ok()
            {
                self.bounds = Some(size);
            }
        }
    }

    impl eframe::App for App {
        fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            crate::client_log::trace("update");
            struct End; impl Drop for End { fn drop(&mut self) { crate::client_log::trace("update end"); } }
            let _end = End;
            self.look_after(ctx);
            self.fill_window();
            ctx.input(|input| {
                let viewport = input.viewport();
                let maximized = viewport.maximized == Some(true);
                let minimized = viewport.minimized == Some(true);
                self.placement.maximized = maximized;
                // Only a normal window's size is worth coming back to.
                if let (false, false, Some(rect)) = (maximized, minimized, viewport.inner_rect) {
                    if rect.width() >= MIN_SIZE[0] && rect.height() >= MIN_SIZE[1] {
                        self.placement.width = rect.width();
                        self.placement.height = rect.height();
                    }
                }
            });
            while let Some(incoming) = self.links.as_ref().and_then(|links| links.next()) {
                use crate::invitation_launch::Offer;
                // The other start gave up waiting: do not act on it late.
                if !incoming.current() {
                    incoming.respond(Offer::Busy);
                    continue;
                }
                if let crate::single_instance::Action::Open(invitation) = &incoming.action {
                    send(
                        &self.events,
                        HostEvent::Invitation {
                            link: invitation.link(),
                        },
                    );
                }
                self.show.store(true, Ordering::SeqCst);
                incoming.respond(Offer::Accepted);
            }
            if self.show.swap(false, Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                if let Some(tray) = &self.tray {
                    tray.prepare_show();
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            if ctx.input(|input| input.viewport().close_requested()) {
                let hide = super::CLOSE_TO_TRAY.load(Ordering::Relaxed)
                    && !self.ending.load(Ordering::SeqCst)
                    && self
                        .tray
                        .as_ref()
                        .is_some_and(|tray| tray.available() && !tray.quitting());
                if let Some(tray) = &self.tray {
                    if hide {
                        // Calls and messages go on; the icon brings Relay back.
                        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                        tray.hide();
                    } else {
                        tray.begin_exit();
                    }
                }
            }
            // Losing focus (such as playing a game on a second monitor) must
            // not hide a visible video. Only suspend when actually hidden.
            let visible = self.tray.as_ref().map_or_else(
                || ctx.input(|input| input.viewport().minimized != Some(true)),
                |tray| tray.window_visible(),
            );
            super::VIDEO_VISIBLE.store(visible, Ordering::Relaxed);
            let tray_ready = self.tray.as_ref().is_some_and(|tray| tray.available());
            super::TRAY_AVAILABLE.store(tray_ready, Ordering::Relaxed);
            if let Some(taskbar) = &mut self.taskbar {
                let count = super::UNREAD_COUNT.load(Ordering::Relaxed);
                let badge = crate::taskbar_badge::Badge::for_count(count);
                let description = match count {
                    0 => String::new(),
                    1 => "1 unread message".to_owned(),
                    n => format!("{n} unread messages"),
                };
                taskbar.show(badge, &description);
            }
            let focused = ctx.input(|input| input.focused);
            // A hidden test window must never take the keyboard.
            if focused && !self.focused && proof_port().is_none() {
                if let Some(view) = &self.view {
                    let _ = view.focus();
                }
            }
            self.focused = focused;
            while let Ok(script) = self.scripts.try_recv() {
                if let Some(view) = &self.view {
                    let _ = view.evaluate_script(&script);
                }
            }
            while let Ok(task) = self.view_tasks.try_recv() {
                if let Some(view) = &self.view {
                    task(view);
                }
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(egui::Color32::from_rgb(17, 18, 20)))
                .show(ctx, |ui| {
                    if let Some(trouble) = self.trouble.clone() {
                        self.recovery(ui, &trouble);
                    }
                });
        }

        fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
            // A hidden test run leaves the person's saved size alone.
            if proof_port().is_none() {
                self.placement.write(&self.placement_file);
            }
            end_within(EXIT_LIMIT);
            crate::client_log::end_run();
            if self.trouble.is_none() && self.watch.closed_while_empty() {
                crate::window_choice::cut_off("Relay was closed while it was empty");
            }
            send(&self.events, HostEvent::Quit);
        }
    }

    /// Closing waits for the connection (16 s at most) and the server on this
    /// PC. Longer than this is a hang.
    const EXIT_LIMIT: Duration = Duration::from_secs(25);

    /// A closed window whose program hangs is worse than a crash: it is
    /// invisible, and every new start is handed to it. So the end is certain.
    fn end_within(limit: Duration) {
        let _ = std::thread::Builder::new().name("relay-exit".into()).spawn(move || {
            std::thread::sleep(limit);
            log_line!("exit", "closing took too long; ending Relay now");
            unsafe {
                use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
                let _ = TerminateProcess(GetCurrentProcess(), 0);
            }
        });
    }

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
        let events: Events = Arc::new(Mutex::new(events));
        let (script_sender, scripts) = mpsc::channel::<String>();
        let token = super::saved_page_token(&config);
        let start_in_tray = std::env::args().any(|arg| arg == "--start-in-tray");
        let placement_file = config.join("web-window.json");
        let placement = Placement::read(&placement_file);
        let mut viewport = egui::ViewportBuilder::default()
            .with_title("Relay")
            .with_inner_size([placement.width, placement.height])
            .with_min_inner_size(MIN_SIZE)
            .with_maximized(placement.maximized)
            .with_active(!start_in_tray)
            .with_visible(!start_in_tray);
        // The same icon as the classic window, in the title bar and taskbar.
        if let Ok(icon) = image::load_from_memory(include_bytes!("../assets/relay.png")) {
            let icon = icon.into_rgba8();
            let (width, height) = icon.dimensions();
            viewport = viewport.with_icon(egui::IconData {
                rgba: icon.into_raw(),
                width,
                height,
            });
        }
        crate::client_log::trace("icon");
        let options = eframe::NativeOptions {
            renderer: eframe::Renderer::Glow,
            // What eframe draws lies behind the page. Waiting for the screen would only hold up this thread, which
            // also hands the page its files, answers and events.
            vsync: false,
            viewport,
            ..Default::default()
        };
        let profile = config.join("web-profile");
        reset_profile(&config, &profile);
        let crashes = previous.failed_starts >= 2
            // The new window may be why. If not, the next start says so.
            && !crate::window_choice::cut_off("Relay ended before it was up, twice");
        if crashes {
            send(&events, HostEvent::Update { install: false });
        }
        let bridge_config = config.clone();
        let show = Arc::new(AtomicBool::new(false));
        let ending = Arc::new(AtomicBool::new(false));
        let other_window = Arc::new(AtomicBool::new(false));
        let bridge = Arc::new(Mutex::new(None::<std::thread::JoinHandle<()>>));
        let bridge_thread = bridge.clone();
        let result = eframe::run_native(
            "Relay",
            options,
            Box::new(move |cc| {
                crate::client_log::trace("window made");
                // A window hidden behind the icon by the clock has a paused
                // render loop; this wakes it at once for a notification
                // click or a second start of Relay.
                let native_wake = if proof_port().is_none() {
                    crate::native_invitation_wake::WindowWake::bind(cc).ok()
                } else {
                    None
                };
                let wake_window: Arc<dyn Fn() + Send + Sync> = match &native_wake {
                    Some(wake) => Arc::new(wake.notifier()),
                    None => Arc::new(|| {}),
                };
                let deliver_scripts = script_sender.clone();
                let deliver_repaint = cc.egui_ctx.clone();
                let host = Host {
                    origin: ORIGIN.to_owned(),
                    gateway: "ws://relay.localhost/gateway".to_owned(),
                    deliver: Box::new(move |json| {
                        let _ = deliver_scripts.send(script(PageOut::Deliver(json)));
                        deliver_repaint.request_repaint();
                    }),
                    token: Some(token),
                    close: Box::new({
                        let window = cc.egui_ctx.clone();
                        let ending = ending.clone();
                        move || {
                            ending.store(true, Ordering::SeqCst);
                            window.send_viewport_cmd(egui::ViewportCommand::Close);
                            window.request_repaint();
                        }
                    }),
                    show: Box::new({
                        let window = cc.egui_ctx.clone();
                        let show = show.clone();
                        let wake_window = wake_window.clone();
                        move || {
                            show.store(true, Ordering::SeqCst);
                            wake_window();
                            window.request_repaint();
                        }
                    }),
                };
                crate::window_choice::on_change(Box::new({
                    let window = cc.egui_ctx.clone();
                    let other_window = other_window.clone();
                    let wake_window = wake_window.clone();
                    move || {
                        other_window.store(true, Ordering::SeqCst);
                        wake_window();
                        window.request_repaint();
                    }
                }));
                let bridge_down = Arc::new(Mutex::new(None));
                let ended = bridge_down.clone();
                let ended_repaint = cc.egui_ctx.clone();
                let thread = std::thread::Builder::new().name("relay-bridge".into()).spawn(move || {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        fluxer_bridge::run(inbox, wake, host, &bridge_config, start)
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
                    ended_repaint.request_repaint();
                });
                match thread {
                    Ok(thread) => {
                        if let Ok(mut bridge) = bridge_thread.lock() {
                            *bridge = Some(thread);
                        }
                    }
                    Err(error) => {
                        if let Ok(mut down) = bridge_down.lock() {
                            *down = Some(error.to_string());
                        }
                    }
                }
                if let Some(links) = &links {
                    let window = cc.egui_ctx.clone();
                    let wake_window = wake_window.clone();
                    links.attach(move || {
                        wake_window();
                        window.request_repaint();
                    });
                }
                let (task_sender, view_tasks) = mpsc::channel::<ViewTask>();
                let _ = VIEW_TASKS.set(Mutex::new((task_sender, cc.egui_ctx.clone())));
                let parent = match cc.window_handle().map(|handle| handle.as_raw()) {
                    Ok(RawWindowHandle::Win32(parent)) => parent,
                    _ => panic!("the Relay window has no Win32 handle"),
                };
                if proof_port().is_some() {
                    cloak(&parent);
                }
                crate::client_log::trace("app");
                let app = Box::new(App {
                    parent: Parent(parent),
                    context: wry::WebContext::new(Some(profile)),
                    view: None,
                    watch: Watch::new(),
                    hung: None,
                    other_window,
                    trouble: crashes.then_some(Trouble::Crashes),
                    retry: None,
                    bridge_down,
                    client,
                    events,
                    scripts,
                    script_sender,
                    view_tasks,
                    bounds: None,
                    focused: false,
                    // A hidden test run has no icon and closes for real.
                    tray: {
                        let tray = if proof_port().is_none() {
                            crate::tray::Tray::bind(cc, start_in_tray).ok()
                        } else {
                            None
                        };
                        let ready = tray.as_ref().is_some_and(|t| t.available());
                        super::TRAY_AVAILABLE.store(ready, Ordering::Relaxed);
                        if start_in_tray && proof_port().is_none() && !ready {
                            cc.egui_ctx
                                .send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        }
                        tray
                    },
                    taskbar: if proof_port().is_none() {
                        crate::taskbar_badge::Taskbar::bind(cc)
                    } else {
                        None
                    },
                    show,
                    ending,
                    placement_file,
                    placement,
                    links,
                    _native_wake: native_wake,
                });
                crate::client_log::trace("app made");
                app
            }),
        );
        // The window's exit told the bridge to stop; let it save its state.
        if let Some(thread) = bridge.lock().ok().and_then(|mut bridge| bridge.take()) {
            let _ = thread.join();
        }
        crate::client_log::end_run();
        match result {
            Ok(()) => 0,
            Err(error) => crate::start_problem::fatal(&format!(
                "Windows could not open its window. This is usually the graphics driver: restart the PC, and update the driver if it happens again.\n\n({error})"
            )),
        }
    }
}

#[cfg(feature = "web-ui-loopback")]
mod loopback {
    //! Developer only. The same origin the window serves, on 127.0.0.1, so a
    //! browser can show the new interface on a system without WebView2.

    use super::{page_message, Client, PageOut, INIT_SCRIPT};
    use crate::fluxer_bridge::{HostEvent, HttpReply};
    use axum::body::Bytes;
    use axum::extract::ws::{Message as Frame, WebSocket, WebSocketUpgrade};
    use axum::extract::State;
    use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
    use axum::response::{IntoResponse, Response as HttpResponse};
    use axum::routing::get;
    use axum::Router;
    use relay_fluxer_bridge::rest;
    use std::sync::{mpsc, Arc, Mutex};

    pub(super) struct Shared {
        client: Client,
        events: Mutex<mpsc::Sender<HostEvent>>,
        /// The host channel of the page that is open, if any.
        page: Mutex<Option<tokio::sync::mpsc::UnboundedSender<String>>>,
        /// The only `Host` and `Origin` this server answers. It refuses pages
        /// of other sites that point a browser at the port.
        authority: String,
    }

    impl Shared {
        fn send(&self, event: HostEvent) -> bool {
            self.events
                .lock()
                .map(|events| events.send(event).is_ok())
                .unwrap_or(false)
        }

        pub(super) fn to_page(&self, out: PageOut) {
            let message = match out {
                PageOut::WsText { conn, text } => {
                    serde_json::json!({"kind": "ws.text", "conn": conn, "text": text})
                }
                PageOut::WsClose { conn, code, reason } => {
                    serde_json::json!({"kind": "ws.close", "conn": conn, "code": code, "reason": reason})
                }
                PageOut::Deliver(json) => {
                    let value =
                        serde_json::from_str::<serde_json::Value>(&json).unwrap_or_default();
                    serde_json::json!({"kind": "deliver", "value": value})
                }
            };
            self.say(message);
        }

        fn say(&self, message: serde_json::Value) {
            if let Ok(page) = self.page.lock() {
                if let Some(page) = page.as_ref() {
                    let _ = page.send(message.to_string());
                }
            }
        }

        /// The way from the new window back to the previous one, as in the
        /// real window.
        pub(super) fn look_after_the_new_window(self: &Arc<Self>) {
            use crate::{
                page_watch::{self, Next, Watch},
                window_choice,
            };
            let load = |shared: &Self| shared.say(serde_json::json!({"kind": "load"}));
            window_choice::on_change(Box::new({
                let shared = self.clone();
                move || load(&shared)
            }));
            let shared = self.clone();
            std::thread::spawn(move || {
                let mut watch = Watch::new();
                while window_choice::state().is_some() {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    // Without a page nobody waits for one.
                    let open = shared.page.lock().is_ok_and(|page| page.as_ref().is_some_and(|page| !page.is_closed()));
                    if !open {
                        continue;
                    }
                    watch.shows(window_choice::new_window());
                    for event in page_watch::take_events() {
                        watch.event(event);
                    }
                    match watch.turn(std::time::Instant::now()) {
                        Next::GoBack if window_choice::give_up("it did not appear") => load(&shared),
                        Next::Reload if window_choice::new_window() => load(&shared),
                        _ => {}
                    }
                }
            });
        }

        fn allowed(&self, headers: &HeaderMap) -> bool {
            let host = headers
                .get(header::HOST)
                .and_then(|value| value.to_str().ok());
            let origin = headers
                .get(header::ORIGIN)
                .and_then(|value| value.to_str().ok());
            host == Some(self.authority.as_str())
                && origin.is_none_or(|origin| origin == format!("http://{}", self.authority))
        }
    }

    pub(super) fn shared(
        port: u16,
        client: Client,
        events: mpsc::Sender<HostEvent>,
    ) -> Arc<Shared> {
        Arc::new(Shared {
            client,
            events: Mutex::new(events),
            page: Mutex::new(None),
            authority: format!("127.0.0.1:{port}"),
        })
    }

    /// `window.ipc` for a browser tab: the host channel as a WebSocket.
    const IPC_OVER_SOCKET: &str = r#"(() => {
  const waiting = [];
  const socket = new WebSocket(`ws://${location.host}/__relay/host`);
  socket.onopen = () => { for (const message of waiting.splice(0)) socket.send(message); };
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (message.kind === 'ws.text') window.__relayWs.text(message.conn, message.text);
    else if (message.kind === 'ws.close') window.__relayWs.close(message.conn, message.code, message.reason);
    else if (message.kind === 'load') location.replace('/channels/@me');
    else if (message.kind === 'deliver' && window.__relayHost) window.__relayHost.deliver(message.value);
  };
  Object.defineProperty(window, 'ipc', { value: Object.freeze({
    postMessage: (text) => { if (socket.readyState === 1) socket.send(text); else waiting.push(text); },
  }) });
})();"#;

    /// The page with the scripts the window would run before it.
    fn with_host_scripts(html: &str) -> String {
        let scripts = format!("<script nonce=\"relay\">{IPC_OVER_SOCKET}\n{INIT_SCRIPT}</script>");
        match html.find("<head>") {
            Some(at) => {
                let split = at + "<head>".len();
                format!("{}{scripts}{}", &html[..split], &html[split..])
            }
            None => format!("{scripts}{html}"),
        }
    }

    pub(super) fn serve(port: u16, shared: Arc<Shared>) {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                log_line!("window", "cannot start the loopback server: {error}");
                return;
            }
        };
        runtime.block_on(async move {
            let app = Router::new()
                .route("/__relay/host", get(host_channel))
                .fallback(page)
                // A file to send is larger than axum's 2 MB. Windows' window has no such limit.
                .layer(axum::extract::DefaultBodyLimit::disable())
                .with_state(shared.clone());
            let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
                Ok(listener) => listener,
                Err(error) => {
                    log_line!("window", "cannot listen on 127.0.0.1:{port}: {error}");
                    shared.send(HostEvent::Quit);
                    return;
                }
            };
            println!("relay-web: serving on http://127.0.0.1:{port}");
            if let Err(error) = axum::serve(listener, app).await {
                log_line!("window", "the loopback server stopped: {error}");
            }
            shared.send(HostEvent::Quit);
        });
    }

    async fn page(
        State(shared): State<Arc<Shared>>,
        method: Method,
        uri: Uri,
        headers: HeaderMap,
        body: Bytes,
    ) -> HttpResponse {
        if !shared.allowed(&headers) {
            return StatusCode::FORBIDDEN.into_response();
        }
        let path = uri.path_and_query().map(|value| value.as_str()).unwrap_or("/");
        let (reply, answer) = tokio::sync::oneshot::channel();
        if let Some(file) = super::file_asked_for(method.as_str(), path) {
            let _ = reply.send(file);
            return respond(&shared, answer).await;
        }
        let sent = shared.send(HostEvent::Http {
            method: method.as_str().to_owned(),
            path_and_query: path.to_owned(),
            body: body.to_vec(),
            reply: Box::new(move |reply_value| {
                let _ = reply.send(reply_value);
            }),
        });
        if !sent {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        respond(&shared, answer).await
    }

    async fn respond(shared: &Shared, answer: tokio::sync::oneshot::Receiver<HttpReply>) -> HttpResponse {
        match answer.await {
            Ok(HttpReply::File(path)) => match shared.client.read(&path) {
                Some(bytes) => (
                    [
                        (header::CONTENT_TYPE, rest::content_type(&path)),
                        (header::CACHE_CONTROL, super::cache_control(&path)),
                    ],
                    bytes,
                )
                    .into_response(),
                None => StatusCode::NOT_FOUND.into_response(),
            },
            Ok(HttpReply::Page) => match shared.client.page() {
                Some(html) => (
                    [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                    with_host_scripts(&rest::page(
                        &html,
                        &format!("http://{}", shared.authority),
                        "relay",
                    )),
                )
                    .into_response(),
                None => StatusCode::NOT_FOUND.into_response(),
            },
            Ok(HttpReply::Json(response)) => {
                let status = StatusCode::from_u16(response.status)
                    .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
                if response.body.is_null() {
                    status.into_response()
                } else {
                    (
                        status,
                        [(header::CONTENT_TYPE, "application/json")],
                        response.body.to_string(),
                    )
                        .into_response()
                }
            }
            Ok(HttpReply::Bytes(mut media)) => (
                StatusCode::from_u16(media.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                [
                    (header::CONTENT_TYPE, media.content_type.clone()),
                    (header::CACHE_CONTROL, "no-store".to_owned()),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
                ],
                std::mem::take(&mut *media.bytes),
            )
                .into_response(),
            Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        }
    }

    async fn host_channel(
        State(shared): State<Arc<Shared>>,
        headers: HeaderMap,
        upgrade: WebSocketUpgrade,
    ) -> HttpResponse {
        if !shared.allowed(&headers) {
            return StatusCode::FORBIDDEN.into_response();
        }
        upgrade.on_upgrade(move |socket| serve_host_channel(socket, shared))
    }

    /// The page's host channel. In the real window this is `window.ipc`;
    /// here a WebSocket carries the same messages, so the same page script
    /// and the same handling run.
    async fn serve_host_channel(mut socket: WebSocket, shared: Arc<Shared>) {
        let (sender, mut outgoing) = tokio::sync::mpsc::unbounded_channel::<String>();
        if let Ok(mut current) = shared.page.lock() {
            *current = Some(sender);
        }
        let out: Arc<dyn Fn(PageOut) + Send + Sync> = {
            let shared = shared.clone();
            Arc::new(move |out| shared.to_page(out))
        };
        loop {
            tokio::select! {
                message = outgoing.recv() => match message {
                    Some(text) => {
                        if socket.send(Frame::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                },
                incoming = socket.recv() => match incoming {
                    Some(Ok(Frame::Text(text))) => {
                        let events = shared.clone();
                        page_message(&move |event| events.send(event), out.clone(), text.as_str());
                    }
                    Some(Ok(Frame::Binary(_) | Frame::Ping(_) | Frame::Pong(_))) => {}
                    Some(Ok(Frame::Close(_))) | Some(Err(_)) | None => break,
                },
            }
        }
        shared.send(HostEvent::WsReset);
    }
}
