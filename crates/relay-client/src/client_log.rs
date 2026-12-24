//! Relay's own log, so a fault leaves something to look at.
//!
//! It is a small text file on this PC and it is never sent anywhere. The
//! shipped program has no console, so before this file every failure was
//! invisible. Only lines Relay chooses to write end up here, and each of them
//! passes [`redact`]: no message text, names, addresses, keys or tokens.
//!
//! Beside the log lies a small mark that Relay is running. When it is still
//! there at the next start, the last run did not end by itself.

use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock,
    },
};

const FILE: &str = "relay.log";
const OLDER: &str = "relay.old.log";
const MARK: &str = "running.json";
/// The log and the older one: at most twice this.
const LIMIT: u64 = 512 * 1024;
const LINE: usize = 500;

/// Write one line to the log (and to stderr in developer builds):
/// `log_line!("update", "check failed: {error}")`.
macro_rules! log_line {
    ($area:literal, $($text:tt)*) => {
        $crate::client_log::write($area, format_args!($($text)*))
    };
}

struct Log {
    folder: PathBuf,
    file: Option<File>,
    size: u64,
    last: String,
    repeats: u32,
}

static TRACE: Mutex<Vec<(u128, String)>> = Mutex::new(Vec::new());
/// Trial only: how far the start is, in milliseconds since 1970.
pub(crate) fn mark(text: impl Into<String>) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    if let Ok(mut trace) = TRACE.lock() { if trace.len() < 600 { trace.push((now, text.into())); } }
}
pub(crate) struct Span(&'static str, std::time::Instant, u128);
pub(crate) fn span(name: &'static str, least: u128) -> Span { Span(name, std::time::Instant::now(), least) }
impl Drop for Span { fn drop(&mut self) { let took = self.1.elapsed().as_millis(); if took >= self.2 { mark(format!("{} took {took}", self.0)); } } }
pub(crate) fn write_marks() {
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(6));
        if let (Some(log), Ok(trace)) = (LOG.get(), TRACE.lock()) {
            let folder = log.lock().map(|l| l.folder.clone()).unwrap_or_default();
            let text: String = trace.iter().map(|(at, what)| format!("{at} {what}\n")).collect();
            let _ = fs::write(folder.join("trace.txt"), text);
        } });
}

static LOG: OnceLock<Mutex<Log>> = OnceLock::new();
static MARKED: AtomicBool = AtomicBool::new(false);
static PAGE_UP: AtomicBool = AtomicBool::new(false);

impl Log {
    fn open(folder: &Path) -> Self {
        let _ = fs::create_dir_all(folder);
        let mut log = Self {
            folder: folder.to_owned(),
            file: None,
            size: 0,
            last: String::new(),
            repeats: 0,
        };
        log.reopen();
        log
    }

    fn reopen(&mut self) {
        let path = self.folder.join(FILE);
        if fs::metadata(&path).is_ok_and(|data| data.len() >= LIMIT) {
            self.file = None;
            let _ = fs::rename(&path, self.folder.join(OLDER));
        }
        self.file = OpenOptions::new().create(true).append(true).open(&path).ok();
        self.size = fs::metadata(&path).map_or(0, |data| data.len());
    }

    fn put(&mut self, text: &str) {
        let line = format!("{} {text}\r\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"));
        if self.size >= LIMIT {
            self.reopen();
        }
        if let Some(file) = &mut self.file {
            if file.write_all(line.as_bytes()).is_ok() {
                self.size += line.len() as u64;
            }
        }
    }

    fn line(&mut self, text: String) {
        if text == self.last {
            self.repeats = self.repeats.saturating_add(1);
            // A fault that repeats for hours is one fact, not a full disk.
            if !self.repeats.is_power_of_two() {
                return;
            }
            let times = self.repeats;
            self.put(&format!("{text} (again, {times} times)"));
            return;
        }
        self.repeats = 0;
        self.put(&text);
        self.last = text;
    }
}

/// Where this start's log belongs. A run with its own profile keeps its log
/// there; the normal profile's log stays on this PC even when its data was
/// moved to another drive, so a missing drive can still be explained.
pub(crate) fn folder_for(args: &[String]) -> Option<PathBuf> {
    if let Ok(Some(root)) = crate::profile_paths::requested_root(args) {
        return Some(root.join("logs"));
    }
    ["RELAY_PROFILE_DIR", "RELAY_CONFIG_DIR"]
        .iter()
        .find_map(std::env::var_os)
        .map(PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("org", "Relay", "Relay")
                .map(|dirs| dirs.data_local_dir().to_path_buf())
        })
        .map(|base| base.join("logs"))
}

pub(crate) fn open(folder: &Path) {
    if LOG.set(Mutex::new(Log::open(folder))).is_ok() {
        watch_panics();
        #[cfg(windows)]
        crash::watch(folder);
    }
}

/// The folder to show when the person asks for the log.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn folder() -> Option<PathBuf> {
    Some(LOG.get()?.lock().ok()?.folder.clone())
}

pub(crate) fn write(area: &'static str, text: fmt::Arguments<'_>) {
    let text = redact(&text.to_string());
    #[cfg(debug_assertions)]
    eprintln!("{area}: {text}");
    if let Some(log) = LOG.get() {
        // A panic while the log was held leaves a usable file.
        let mut log = log.lock().unwrap_or_else(|held| held.into_inner());
        log.line(format!("{area}: {text}"));
    }
}

// ---------------------------------------------------------------------------
// The mark of a running Relay

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Previous {
    /// The last run neither closed by itself nor was replaced by an update.
    pub(crate) unclean: bool,
    /// Starts in a row that ended that way before the interface was up.
    pub(crate) failed_starts: u32,
}

fn read_mark(folder: &Path) -> Option<serde_json::Value> {
    serde_json::from_slice(&fs::read(folder.join(MARK)).ok()?).ok()
}

fn write_mark(folder: &Path, up: bool, failed_starts: u32) {
    let mark = serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "interface": up,
        "failed_starts": failed_starts,
    });
    let _ = fs::write(folder.join(MARK), mark.to_string());
}

fn begin(folder: &Path) -> Previous {
    let previous = read_mark(folder).map_or_else(Previous::default, |mark| {
        let up = mark["interface"].as_bool() == Some(true);
        let same_version = mark["version"].as_str() == Some(env!("CARGO_PKG_VERSION"));
        let before = mark["failed_starts"].as_u64().unwrap_or(0).min(1000) as u32;
        Previous {
            unclean: true,
            // Another version deserves a normal start of its own.
            failed_starts: if up || !same_version { 0 } else { before + 1 },
        }
    });
    write_mark(folder, false, previous.failed_starts);
    previous
}

/// The one Relay of this profile starts.
pub(crate) fn begin_run() -> Previous {
    let Some(folder) = folder() else {
        return Previous::default();
    };
    let previous = begin(&folder);
    MARKED.store(true, Ordering::Release);
    if previous.unclean {
        write(
            "start",
            format_args!(
                "the last run ended without closing (a crash, a forced stop, or the PC was turned off); failed starts in a row: {}",
                previous.failed_starts
            ),
        );
    }
    previous
}

/// The interface is on screen: this start worked.
pub(crate) fn interface_up() {
    if PAGE_UP.swap(true, Ordering::AcqRel) {
        return;
    }
    write("start", format_args!("the interface is up"));
    if MARKED.load(Ordering::Acquire) {
        if let Some(folder) = folder() {
            write_mark(&folder, true, 0);
        }
    }
}

/// Relay ends because it was asked to.
pub(crate) fn end_run() {
    if MARKED.swap(false, Ordering::AcqRel) {
        write("exit", format_args!("Relay closes"));
        if let Some(folder) = folder() {
            let _ = fs::remove_file(folder.join(MARK));
        }
    }
}

// ---------------------------------------------------------------------------
// What may be written

/// Takes out what a log must not hold: addresses, names of people, quoted
/// text, keys and ids. It errs on the side of taking out too much.
pub(crate) fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len().min(LINE));
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        if out.len() >= LINE {
            out.push('…');
            break;
        }
        // Quoted text can be anything, for example a part of a message.
        if matches!(first, '"' | '`' | '“' | '”') {
            let after = &rest[first.len_utf8()..];
            let end = after.find(['"', '`', '“', '”']);
            out.push_str("<text>");
            rest = match end {
                Some(end) => {
                    let closing = after[end..].chars().next().map_or(0, char::len_utf8);
                    &after[end + closing..]
                }
                None => "",
            };
            continue;
        }
        if first.is_whitespace() || first.is_control() {
            out.push(' ');
            rest = &rest[first.len_utf8()..];
            continue;
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '"' | '`' | '“' | '”'))
            .unwrap_or(rest.len());
        let (word, next) = rest.split_at(end);
        // A folder of a person can hold a space, so it is cut from the whole
        // rest of the line, up to the next separator.
        if let Some(home) = home_name(word, rest) {
            out.push_str(&rest[..home.0]);
            out.push_str("<user>");
            rest = &rest[home.1..];
            continue;
        }
        out.push_str(&word_without_secrets(word));
        rest = next;
    }
    out
}

/// The span of the user name in a path that starts in `word`.
fn home_name(word: &str, rest: &str) -> Option<(usize, usize)> {
    let lower = word.to_ascii_lowercase();
    ["\\users\\", "/users/", "/home/"].iter().find_map(|folder| {
        let start = lower.find(folder)? + folder.len();
        let name = &rest[start..];
        let end = name
            .find(['\\', '/', ':', '"', '\n', '\r'])
            .unwrap_or_else(|| name.find(char::is_whitespace).unwrap_or(name.len()));
        (end > 0 && !name.starts_with("<user>")).then_some((start, start + end))
    })
}

fn word_without_secrets(word: &str) -> String {
    if word.contains("://") {
        return "<address>".into();
    }
    if word.contains('@') {
        return "<name>".into();
    }
    let mut out = String::with_capacity(word.len());
    let piece = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '+' | '=' | '%' | '~');
    let mut rest = word;
    while !rest.is_empty() {
        let end = rest.find(|c| !piece(c)).unwrap_or(rest.len());
        let (part, next) = rest.split_at(end);
        out.push_str(if part.is_empty() {
            ""
        } else if is_address(part) {
            "<address>"
        } else if is_secret(part) {
            "<id>"
        } else {
            part
        });
        // The separator itself, and an IPv6 address, which is made of them.
        let Some(separator) = next.chars().next() else { break };
        out.push(separator);
        rest = &next[separator.len_utf8()..];
    }
    if word.matches(':').count() >= 3
        && word
            .trim_matches(|c: char| !c.is_ascii_hexdigit() && c != ':')
            .chars()
            .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.' | '%' | ']'))
    {
        return "<address>".into();
    }
    out
}

/// `chat.example.com`, `100.70.1.2`; not `2.0.12`, `web.zip` or `main.rs`.
fn is_address(part: &str) -> bool {
    let part = part.trim_matches(|c: char| !c.is_alphanumeric());
    let labels: Vec<&str> = part.split('.').collect();
    if labels.len() < 2 || labels.iter().any(|label| label.is_empty()) {
        return false;
    }
    if labels.iter().all(|label| label.bytes().all(|b| b.is_ascii_digit())) {
        return labels.len() == 4 && part != "127.0.0.1" && part != "0.0.0.0";
    }
    const FILES: &[&str] = &[
        "rs", "js", "ts", "tsx", "css", "html", "wasm", "zip", "exe", "dll", "json", "log", "ps1",
        "db", "part", "tmp", "damaged", "ico", "png", "sys", "drv", "toml",
    ];
    let last = labels[labels.len() - 1];
    last.len() >= 2
        && last.chars().all(char::is_alphabetic)
        && !FILES.contains(&last.to_ascii_lowercase().as_str())
}

/// A key, token, hash or id: long, and not made of words.
fn is_secret(part: &str) -> bool {
    let length = part.chars().count();
    let digits = part.chars().filter(char::is_ascii_digit).count();
    if length >= 12 && digits == length {
        return true;
    }
    if length >= 16 && digits >= 2 {
        return true;
    }
    let mixed = part.chars().any(char::is_uppercase) && part.chars().any(char::is_lowercase);
    length >= 40 || (length >= 24 && mixed)
}

// ---------------------------------------------------------------------------
// Panics

/// What a panic may say in the log. A formatted message can hold anything,
/// such as the text a slice was cut from, so only known ones are kept.
fn panic_text(message: &str, fixed: bool) -> String {
    const KNOWN: &[&str] = &[
        "called `Option::unwrap()` on a `None` value",
        "called `Result::unwrap()` on an `Err` value",
        "index out of bounds: the len is ",
        "already borrowed",
        "already mutably borrowed",
        "attempt to ",
        "RefCell already ",
        "slice index starts at ",
        "range start index ",
        "range end index ",
    ];
    if fixed {
        return redact(message);
    }
    match KNOWN.iter().find(|known| message.starts_with(*known)) {
        Some(known) if known.contains('`') => known.replace('`', ""),
        Some(_) => redact(message),
        None => "its message is not kept".into(),
    }
}

fn watch_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let text = match (payload.downcast_ref::<&'static str>(), payload.downcast_ref::<String>()) {
            (Some(text), _) => panic_text(text, true),
            (None, Some(text)) => panic_text(text, false),
            _ => panic_text("", false),
        };
        let place = info.location().map_or_else(
            || "an unknown place".to_owned(),
            |at| {
                // Only the file: the folder belongs to whoever built Relay.
                let file = at.file().rsplit(['/', '\\']).next().unwrap_or_default();
                format!("{file}:{}", at.line())
            },
        );
        let thread = std::thread::current();
        write(
            "panic",
            format_args!("in {place}, thread {}: {text}", thread.name().unwrap_or("without a name")),
        );
        before(info);
    }));
}

// ---------------------------------------------------------------------------
// Faults of the interface

/// One error of the page, reduced to what the code says about itself. The
/// text of an error can quote a message, so only known forms are kept.
pub(crate) fn page_error(kind: &str, message: &str, source: &str) {
    let word = |text: &str| {
        !text.is_empty() && text.len() <= 60 && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.'))
    };
    let kind = if word(kind) { kind } else { "Error" };
    let text = if let Some(rest) = message.split("Minified React error #").nth(1) {
        let number: String = rest.chars().take_while(char::is_ascii_digit).take(5).collect();
        format!("React error {number}")
    } else if let Some(name) = message.strip_suffix(" is not a function").filter(|name| word(name)) {
        format!("{name} is not a function")
    } else if let Some(name) = message.strip_suffix(" is not defined").filter(|name| word(name)) {
        format!("{name} is not defined")
    } else if let Some(name) = message
        .strip_prefix("Cannot read properties of undefined (reading '")
        .or_else(|| message.strip_prefix("Cannot read properties of null (reading '"))
        .and_then(|rest| rest.strip_suffix("')"))
        .filter(|name| word(name))
    {
        format!("read of {name} on nothing")
    } else if message.starts_with("Failed to fetch dynamically imported module") {
        "a part of the interface could not be loaded".into()
    } else {
        "its message is not kept".into()
    };
    // `http://relay.localhost/assets/index-1a2b3c.js:1:2345`
    let place = source.rsplit('/').next().unwrap_or_default();
    let place = if place.len() <= 90 && place.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':')) {
        place
    } else {
        ""
    };
    // The file name is a content hash, which `redact` would take out.
    let line = format!("page: {kind}: {}{}{place}", redact(&text), if place.is_empty() { "" } else { " in " });
    if let Some(log) = LOG.get() {
        log.lock().unwrap_or_else(|held| held.into_inner()).line(line);
    }
}

// ---------------------------------------------------------------------------
// Crashes outside Rust

#[cfg(windows)]
mod crash {
    //! A fault in native code (a driver, WebRTC, WebView2's loader) ends the
    //! process without a panic. The filter notes the code and the place as
    //! "module + offset"; no memory is saved.
    use std::{
        fmt::Write as _,
        os::windows::io::IntoRawHandle,
        path::Path,
        sync::atomic::{AtomicIsize, Ordering},
    };
    use windows::Win32::{
        Foundation::{HANDLE, HMODULE},
        Storage::FileSystem::WriteFile,
        System::{
            Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS},
            LibraryLoader::{
                GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            },
        },
    };

    static FILE: AtomicIsize = AtomicIsize::new(0);

    pub(super) fn watch(folder: &Path) {
        // Opened now: opening a file inside a crashed process may not work.
        let Ok(file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(folder.join("crash.log"))
        else {
            return;
        };
        FILE.store(file.into_raw_handle() as isize, Ordering::Release);
        unsafe {
            SetUnhandledExceptionFilter(Some(filter));
        }
    }

    /// Text on the stack: the heap may be what broke.
    struct Line {
        bytes: [u8; 512],
        used: usize,
    }
    impl std::fmt::Write for Line {
        fn write_str(&mut self, text: &str) -> std::fmt::Result {
            let room = self.bytes.len() - self.used;
            let take = text.len().min(room);
            self.bytes[self.used..self.used + take].copy_from_slice(&text.as_bytes()[..take]);
            self.used += take;
            Ok(())
        }
    }

    unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
        const CONTINUE_SEARCH: i32 = 0;
        let file = FILE.swap(0, Ordering::AcqRel);
        if file == 0 || info.is_null() || (*info).ExceptionRecord.is_null() {
            return CONTINUE_SEARCH;
        }
        let record = &*(*info).ExceptionRecord;
        let address = record.ExceptionAddress as usize;
        let mut line = Line { bytes: [0; 512], used: 0 };
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |now| now.as_secs());
        let _ = write!(
            line,
            "{seconds} Relay {} crashed: code {:#010x} at ",
            env!("CARGO_PKG_VERSION"),
            record.ExceptionCode.0 as u32
        );
        let mut module = HMODULE::default();
        let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        if GetModuleHandleExW(flags, windows::core::PCWSTR(address as *const u16), &mut module).is_ok() {
            let mut path = [0u16; 512];
            let length = GetModuleFileNameW(module, &mut path) as usize;
            let path = &path[..length.min(512)];
            let name = path.rsplit(|c| *c == u16::from(b'\\')).next().unwrap_or_default();
            for unit in name {
                let _ = line.write_char(char::from_u32(u32::from(*unit)).filter(char::is_ascii).unwrap_or('?'));
            }
            let _ = write!(line, "+{:#x}\r\n", address.wrapping_sub(module.0 as usize));
        } else {
            let _ = write!(line, "an address outside every module\r\n");
        }
        let _ = WriteFile(HANDLE(file as *mut _), Some(&line.bytes[..line.used]), None, None);
        CONTINUE_SEARCH
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_holds_no_address_name_key_or_quoted_text() {
        for (text, kept) in [
            ("could not reach https://chat.example.com/api/x?token=abc now", "could not reach <address> now"),
            ("host chat.example.com:4580 refused", "host <address>:4580 refused"),
            ("peer 100.70.1.2:7000 gone", "peer <address>:7000 gone"),
            ("route fe80::1c2:3aff:fe12:9 gone", "route <address> gone"),
            ("invalid type: string \"see you at 8\", expected u32", "invalid type: string <text>, expected u32"),
            ("byte index 3 of `hej med dig`", "byte index 3 of <text>"),
            ("an open quote \"never closed", "an open quote <text>"),
            ("signed in as anna@chat", "signed in as <name>"),
            ("server 4be44aef-8c98-4db6-a9d5-81c2eb311330 left", "server <id> left"),
            ("token=eyJhbGciOiJIUzI1NiIsInR5cCI6 used", "<id> used"),
            ("sha 7b5bb55bc53fe570a2cbb83d4542fea2ed7459397a79f98d7d02a4a9f9ccf718", "sha <id>"),
            (r"open C:\Users\Anna Lind\AppData\Local\Relay\x.json failed", r"open C:\Users\<user>\AppData\Local\Relay\x.json failed"),
            ("open /home/anna/.config/relay failed", "open /home/<user>/.config/relay failed"),
            ("two\nlines", "two lines"),
        ] {
            assert_eq!(redact(text), kept, "{text}");
        }
        for text in [
            "Relay 2.0.12 on 127.0.0.1:4580 with web.zip and main.rs:12",
            "The connection timed out (os error 10060)",
            "WebView2 131.0.2903.86 found",
        ] {
            let kept = redact(text);
            assert!(!kept.contains("<id>") && !kept.contains("<text>"), "{kept}");
        }
        assert_eq!(redact("Relay 2.0.12 uses web.zip"), "Relay 2.0.12 uses web.zip");
        assert!(redact(&"word ".repeat(500)).len() < LINE + 40);
    }

    #[test]
    fn a_panic_never_quotes_what_it_was_working_on() {
        assert_eq!(panic_text("the list is empty", true), "the list is empty");
        let slice = "byte index 4 is out of bounds of `hemmelig besked`";
        assert_eq!(panic_text(slice, false), "its message is not kept");
        let unwrap = "called `Result::unwrap()` on an `Err` value: Secret(\"abc\")";
        assert_eq!(panic_text(unwrap, false), "called Result::unwrap() on an Err value");
        assert_eq!(
            panic_text("index out of bounds: the len is 3 but the index is 7", false),
            "index out of bounds: the len is 3 but the index is 7"
        );
    }

    #[test]
    fn a_start_that_never_showed_the_interface_is_counted_until_one_works() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        assert_eq!(begin(folder), Previous::default());
        assert_eq!(begin(folder), Previous { unclean: true, failed_starts: 1 });
        assert_eq!(begin(folder), Previous { unclean: true, failed_starts: 2 });
        // The interface came up; a later crash is no failed start.
        write_mark(folder, true, 0);
        assert_eq!(begin(folder), Previous { unclean: true, failed_starts: 0 });
        // A new version starts normally whatever the old one did.
        fs::write(folder.join(MARK), r#"{"version":"0.0.1","interface":false,"failed_starts":4}"#).unwrap();
        assert_eq!(begin(folder).failed_starts, 0);
        fs::write(folder.join(MARK), "not json").unwrap();
        assert_eq!(begin(folder), Previous::default());
    }

    #[test]
    fn the_log_stays_small_and_a_repeated_fault_is_one_line_with_a_count() {
        let folder = tempfile::tempdir().unwrap();
        let mut log = Log::open(folder.path());
        for _ in 0..1000 {
            log.line("start: the same".into());
        }
        let text = fs::read_to_string(folder.path().join(FILE)).unwrap();
        assert_eq!(text.lines().count(), 1 + 10, "{text}");
        assert!(text.contains("(again, 512 times)"));
        for number in 0..30_000 {
            log.line(format!("start: line {number} with some more words in it"));
        }
        let size = |name| fs::metadata(folder.path().join(name)).unwrap().len();
        assert!(size(FILE) <= LIMIT + 200 && size(OLDER) <= LIMIT + 200);
    }
}
