//! Relay's window on Android. The browser surface is the app's; its requests
//! and messages come here through `android/mod.rs`, and the rules for a page
//! that does not appear are those of the Windows window in `web_shell.rs`.

use crate::android::way;
use crate::fluxer_bridge::alerts;
use super::{page_message, Client, PageOut, INIT_SCRIPT, UNREAD_COUNT, VIDEO_VISIBLE};
use crate::fluxer_bridge::{self, Host, HostEvent, HttpReply, Start};
use crate::page_watch::{self, Next, Watch};
use relay_fluxer_bridge::rest;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

/// What the page has as its origin. It is the one of the Windows window.
const ORIGIN: &str = "http://relay.localhost";

/// The page's half of the way to the app, before the scripts every window has.
const PAGE_SCRIPT: &str = include_str!("page.js");

struct Window {
    client: Client,
    events: Mutex<mpsc::Sender<HostEvent>>,
}

static WINDOW: OnceLock<Window> = OnceLock::new();
static FOCUSED: AtomicBool = AtomicBool::new(false);

impl Window {
    fn send(&self, event: HostEvent) -> bool {
        self.events.lock().is_ok_and(|events| events.send(event).is_ok())
    }
}

/// The person has Relay on the screen right now.
pub(crate) fn focused() -> bool {
    FOCUSED.load(Ordering::Relaxed)
}

pub(super) fn request_repaint() {
    crate::android::tell("badge", UNREAD_COUNT.load(Ordering::Relaxed).into());
}

pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) content_type: String,
    pub(crate) cache: &'static str,
    pub(crate) body: Zeroizing<Vec<u8>>,
}

impl Answer {
    fn new(status: u16, content_type: &str, cache: &'static str, body: Vec<u8>) -> Self {
        Self { status, content_type: content_type.to_owned(), cache, body: Zeroizing::new(body) }
    }
    fn missing() -> Self {
        Self::new(404, "text/plain", "no-store", Vec::new())
    }
}

fn with_host_scripts(html: &str) -> String {
    let scripts = format!("<script nonce=\"relay\">{PAGE_SCRIPT}\n{INIT_SCRIPT}</script>");
    match html.split_once("<head>") {
        Some((before, after)) => format!("{before}<head>{scripts}{after}"),
        None => format!("{scripts}{html}"),
    }
}

/// Answers one request of the page. It waits, on a thread of the app's.
pub(crate) fn request(method: String, path_and_query: String, body: Vec<u8>) -> Option<Answer> {
    let window = WINDOW.get()?;
    let (reply, answer) = mpsc::sync_channel(1);
    let sent = window.send(HostEvent::Http {
        method,
        path_and_query,
        body,
        reply: Box::new(move |value| {
            let _ = reply.send(value);
        }),
    });
    if !sent {
        return None;
    }
    Some(match answer.recv().ok()? {
        HttpReply::File(path) => match window.client.read(&path) {
            Some(bytes) => Answer::new(200, rest::content_type(&path), super::cache_control(&path), bytes),
            None => Answer::missing(),
        },
        HttpReply::Page => match window.client.page() {
            Some(html) => {
                let html = with_host_scripts(&rest::page(&html, ORIGIN, "relay"));
                Answer::new(200, "text/html", "no-store", html.into_bytes())
            }
            None => Answer::missing(),
        },
        HttpReply::Json(response) => {
            let body = if response.body.is_null() { Vec::new() } else { response.body.to_string().into_bytes() };
            Answer::new(response.status, "application/json", "no-store", body)
        }
        HttpReply::Bytes(mut media) => {
            let bytes = std::mem::take(&mut *media.bytes);
            Answer::new(media.status, &media.content_type, "no-store", bytes)
        }
    })
}

fn to_page(out: PageOut) {
    let message = match out {
        PageOut::WsText { conn, text } => json!({"kind": "ws.text", "conn": conn, "text": text}),
        PageOut::WsClose { conn, code, reason } => {
            json!({"kind": "ws.close", "conn": conn, "code": code, "reason": reason})
        }
        PageOut::Deliver(value) => {
            json!({"kind": "deliver", "value": serde_json::from_str::<Value>(&value).unwrap_or_default()})
        }
    };
    crate::android::tell("page", message);
}

/// A message of the page.
pub(crate) fn heard(text: &str) {
    if let Some(on) = text.strip_prefix("notifications ") {
        return alerts::switched(on == "on");
    }
    if let Some(window) = WINDOW.get() {
        page_message(&|event| window.send(event), Arc::new(to_page), text);
    }
}

/// The bridge looks around now, also when it rests.
fn wake() {
    if let Some(window) = WINDOW.get() {
        window.send(HostEvent::Wake);
    }
}

/// On Windows this waits for the window's thread; the app has its own way.
pub(crate) fn with_webview(run: Box<dyn FnOnce(&()) + Send>) {
    run(&());
}

pub(crate) fn happened(what: &str, with: &Value) {
    match what {
        "decline" | "hangup" | "routes" | "screen" | "screen.failed" => {
            if let Some(window) = WINDOW.get() {
                window.send(HostEvent::Phone { what: what.to_owned(), with: with.clone() });
            }
        }
        "focus" => {
            let here = with.as_bool() == Some(true);
            FOCUSED.store(here, Ordering::Relaxed);
            VIDEO_VISIBLE.store(here, Ordering::Relaxed);
            if here {
                way::look();
            }
            wake();
        }
        "invitation" => {
            let link = with.as_str().and_then(|link| crate::invitation::Invitation::parse(link).ok());
            if let (Some(window), Some(link)) = (WINDOW.get(), link) {
                window.send(HostEvent::Invitation { link: link.link() });
            }
        }
        "quit" => {
            if let Some(window) = WINDOW.get() {
                window.send(HostEvent::Quit);
            }
        }
        "network" => way::changed(),
        "look" => way::look(),
        // A notification was tapped: here is the page's address for it.
        "open" => {
            if let Some(address) = with.as_str() {
                alerts::open(address);
                wake();
            }
        }
        "notification.gone" => alerts::gone(with.as_str().unwrap_or_default()),
        // The app let go of the page, as Android asks of a window nobody sees.
        "page.left" => {
            if let Some(window) = WINDOW.get() {
                window.send(HostEvent::WsReset);
            }
        }
        // The page's process ended, which Android does when memory is short.
        "page.gone" => page_watch::report(page_watch::Event::Down),
        _ => {}
    }
}

pub(super) fn run(
    client: Client,
    config: PathBuf,
    events: mpsc::Sender<HostEvent>,
    inbox: mpsc::Receiver<HostEvent>,
    wake: impl Fn() + Send + Sync + 'static,
    start: Start,
) -> i32 {
    if WINDOW.set(Window { client, events: Mutex::new(events) }).is_err() {
        return 1;
    }
    let host = Host {
        origin: ORIGIN.to_owned(),
        gateway: "ws://relay.localhost/gateway".to_owned(),
        deliver: Box::new(|json| to_page(PageOut::Deliver(json))),
        token: Some(super::saved_page_token(&config)),
        close: Box::new(|| {
            crate::android::tell("close", Value::Null);
        }),
        show: Box::new(|| {
            crate::android::tell("show", Value::Null);
        }),
    };
    let ended = Arc::new(AtomicBool::new(false));
    let watching = std::thread::Builder::new().name("relay-page-watch".into()).spawn({
        let ended = ended.clone();
        move || watch(&ended)
    });
    // The app may load the page now.
    crate::android::tell("ready", ORIGIN.into());
    let result = fluxer_bridge::run(inbox, wake, host, &config, start);
    ended.store(true, Ordering::SeqCst);
    if let Ok(watching) = watching {
        let _ = watching.join();
    }
    crate::client_log::end_run();
    match result {
        Ok(()) => 0,
        Err(error) => {
            log_line!("window", "the bridge ended: {error}");
            crate::android::tell("trouble", "bridge".into());
            1
        }
    }
}

/// Loads a page again that did not appear, and shows the app's own recovery
/// screen when that does not help.
fn watch(ended: &AtomicBool) {
    let mut watch = Watch::new();
    let mut looked = Instant::now();
    let mut trouble = false;
    while !ended.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(if focused() { 500 } else { 3_000 }));
        // The phone may put a page nobody sees to sleep; that is no fault.
        let asleep = looked.elapsed() > Duration::from_secs(5) || !focused();
        looked = Instant::now();
        for event in page_watch::take_events() {
            watch.event(event);
        }
        if watch.up() && std::mem::take(&mut trouble) {
            crate::android::tell("trouble", Value::Null);
        }
        if asleep {
            watch.again();
            continue;
        }
        if trouble {
            continue;
        }
        match watch.turn(looked) {
            Next::Wait => {}
            Next::Reload | Next::GoBack => {
                log_line!("window", "the interface did not appear; loading it again");
                crate::android::tell("reload", Value::Null);
            }
            Next::Recover => {
                log_line!("window", "the interface did not appear again; showing the recovery screen");
                trouble = true;
                crate::android::tell("trouble", "page".into());
            }
        }
    }
}
