// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/transport/RestTransport.ts

//! One request on its way, by `XMLHttpRequest`, because only that tells how much of an upload has been sent.

use super::{Kind, Method};
use crate::listeners::{Listeners, Subscription};
use crate::turns::Waiting;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use view::Str;
use wasm_bindgen::prelude::*;

#[derive(Clone, Default)]
pub enum Body {
    #[default]
    Empty,
    Json(Value),
    Form(web_sys::FormData),
    Blob(web_sys::Blob),
    /// It could not be made into JSON.
    Unwritable(String),
}

/// What is sent.
pub struct Outgoing {
    pub method: Method,
    /// As the caller wrote it.
    pub path: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Body,
    pub wants_blob: bool,
    pub timeout: u32,
    pub progress: Option<Rc<dyn Fn(f64, Option<f64>)>>,
}

impl Outgoing {
    pub fn is_authorized(&self) -> bool {
        self.headers.iter().any(|(name, _)| name == "Authorization")
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Reply {
    pub status: u16,
    /// Names in lower case.
    pub headers: BTreeMap<String, String>,
    pub text: Str,
    pub blob: Option<web_sys::Blob>,
}

impl Reply {
    /// For tests: a JSON answer.
    pub fn of(status: u16, body: Value) -> Self {
        let headers = [("content-type".to_string(), "application/json".to_string())].into();
        Self { status, headers, text: body.to_string().into(), blob: None }
    }
    pub fn is_ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }
    pub fn json(&self) -> Option<Value> {
        let is_json = self.header("content-type").is_some_and(|kind| kind.contains("application/json"));
        is_json.then(|| serde_json::from_str(&self.text).ok()).flatten()
    }
    /// Seconds, from the header: a number or a date.
    pub fn retry_after(&self) -> Option<f64> {
        let text = self.header("retry-after")?.trim();
        if let Ok(seconds) = text.parse::<f64>() {
            return Some(seconds);
        }
        let date = if cfg!(target_arch = "wasm32") { js_sys::Date::parse(text) } else { f64::NAN };
        date.is_finite().then(|| ((date - crate::timers::now()) / 1000.0).max(0.0))
    }
}

pub(super) enum Outcome {
    Reply(Reply),
    None(Kind),
}

/// Where the API is.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Routing {
    /// `https://relay.example/api`
    pub base: String,
    pub version: u32,
}

pub(super) struct Target {
    pub url: String,
    /// The API of the server that this page belongs to; the token goes nowhere else.
    pub is_own: bool,
}

type Answer = Rc<dyn Fn(&Outgoing) -> Reply>;

thread_local! {
    static ROUTING: RefCell<Option<Routing>> = const { RefCell::new(None) };
    static ANSWER: RefCell<Option<Answer>> = const { RefCell::new(None) };
}

pub(crate) fn configure(routing: Option<Routing>) {
    ROUTING.replace(routing);
}

/// For tests: every request of this thread is answered by `answer` and none is sent.
pub fn answer_with(answer: impl Fn(&Outgoing) -> Reply + 'static) {
    ANSWER.replace(Some(Rc::new(answer)));
    if ROUTING.with_borrow(Option::is_none) {
        configure(Some(Routing { base: String::new(), version: 1 }));
    }
}

fn is_absolute(path: &str) -> bool {
    path.starts_with("//") || path.split_once("://").is_some_and(|(scheme, _)| scheme.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"+.-".contains(&byte)))
}

pub(super) fn target(path: &str) -> Option<Target> {
    if is_absolute(path) {
        return Some(Target { url: path.into(), is_own: false });
    }
    let Routing { base, version } = ROUTING.with_borrow(Clone::clone)?;
    let url = format!("{base}/v{version}{path}");
    let is_own = !is_absolute(&url) || cfg!(not(target_arch = "wasm32")) || is_page_origin(&url);
    Some(Target { url, is_own })
}

fn is_page_origin(url: &str) -> bool {
    let page = view::dom::window().location().origin().ok();
    web_sys::Url::new(url).ok().map(|url| url.origin()) == page
}

pub(super) fn token() -> Option<Str> {
    rx::untracked(|| crate::session::session().token())
}

/// The server closed itself to this person or to this network.
#[derive(Clone, Debug, PartialEq)]
pub enum Blocked {
    /// `CONTENT_BLOCKED`
    Content,
    /// The answer's body; `listed` when only some networks are let in.
    Network { body: Value, listed: bool },
}

rx::store! { fn blocked() -> Listeners<Blocked> = Listeners::new(); }

/// For the windows that say so.
pub fn on_blocked(show: impl Fn(&Blocked) + 'static) -> Subscription {
    blocked().add(show)
}

pub(super) fn tell_refused(reply: &Reply, authorized: bool, says_blocked: bool) {
    let Some(body) = reply.json() else { return };
    match body.get("code").and_then(Value::as_str) {
        Some("CONTENT_BLOCKED") if says_blocked => blocked().tell(&Blocked::Content),
        Some(code @ ("GLOBAL_IP_BANNED" | "GLOBAL_IP_TEMPORARILY_BANNED" | "GLOBAL_NETWORK_NOT_ALLOWED")) if authorized => {
            let listed = code == "GLOBAL_NETWORK_NOT_ALLOWED";
            blocked().tell(&Blocked::Network { body, listed });
        }
        _ => {}
    }
}

pub(crate) fn is_online() -> bool {
    cfg!(not(target_arch = "wasm32")) || view::dom::window().navigator().on_line()
}

pub(super) async fn until_online() {
    if is_online() {
        return;
    }
    let waiting = Rc::new(Waiting::new());
    let _listener = view::Listener::new(&view::dom::window(), "online", {
        let waiting = waiting.clone();
        move |_: web_sys::Event| waiting.look_again()
    });
    waiting.until(is_online).await;
}

pub(super) async fn send(outgoing: Outgoing) -> Outcome {
    if let Some(answer) = ANSWER.with_borrow(Clone::clone) {
        return Outcome::Reply(answer(&outgoing));
    }
    if cfg!(not(target_arch = "wasm32")) {
        return Outcome::None(Kind::Network);
    }
    // A request that cannot even be made (a refused header, a broken address) is no answer either.
    match Running::start(&outgoing) {
        Ok(running) => running.outcome().await,
        Err(error) => {
            web_sys::console::error_2(&"[RestClient] a request could not be made".into(), &error);
            Outcome::None(Kind::Network)
        }
    }
}

/// The request ends when this is dropped.
struct Running {
    request: web_sys::XmlHttpRequest,
    over: Rc<Cell<bool>>,
    late: Rc<Cell<bool>>,
    waiting: Rc<Waiting>,
    wants_blob: bool,
    _closures: Vec<Closure<dyn Fn(web_sys::ProgressEvent)>>,
}

impl Running {
    fn start(outgoing: &Outgoing) -> Result<Self, JsValue> {
        let request = web_sys::XmlHttpRequest::new()?;
        let (over, late, waiting) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)), Rc::new(Waiting::new()));
        let mut closures: Vec<Closure<dyn Fn(web_sys::ProgressEvent)>> = Vec::new();
        request.open(outgoing.method.name(), &outgoing.url)?;
        if outgoing.wants_blob {
            request.set_response_type(web_sys::XmlHttpRequestResponseType::Blob);
        }
        request.set_timeout(outgoing.timeout);
        for (name, value) in &outgoing.headers {
            request.set_request_header(name, value)?;
        }
        if let Some(progress) = outgoing.progress.clone() {
            let run = Closure::<dyn Fn(web_sys::ProgressEvent)>::new(move |event: web_sys::ProgressEvent| {
                rx::batch(|| progress(event.loaded(), event.length_computable().then(|| event.total())));
            });
            request.upload()?.set_onprogress(Some(run.as_ref().unchecked_ref()));
            closures.push(run);
        }
        let timed_out = Closure::<dyn Fn(web_sys::ProgressEvent)>::new({
            let late = late.clone();
            move |_| late.set(true)
        });
        request.set_ontimeout(Some(timed_out.as_ref().unchecked_ref()));
        let ended = Closure::<dyn Fn(web_sys::ProgressEvent)>::new({
            let (over, waiting) = (over.clone(), waiting.clone());
            move |_| {
                over.set(true);
                waiting.look_again();
            }
        });
        request.set_onloadend(Some(ended.as_ref().unchecked_ref()));
        closures.extend([timed_out, ended]);
        match &outgoing.body {
            Body::Empty | Body::Unwritable(_) => request.send()?,
            Body::Json(value) => request.send_with_opt_str(Some(&value.to_string()))?,
            Body::Form(form) => request.send_with_opt_form_data(Some(form))?,
            Body::Blob(blob) => request.send_with_opt_blob(Some(blob))?,
        }
        Ok(Self { request, over, late, waiting, wants_blob: outgoing.wants_blob, _closures: closures })
    }

    async fn outcome(self) -> Outcome {
        self.waiting.until(|| self.over.get()).await;
        let status = self.request.status().unwrap_or(0);
        if status == 0 {
            return Outcome::None(if self.late.get() { Kind::Timeout } else { Kind::Network });
        }
        let headers = self.request.get_all_response_headers().unwrap_or_default();
        let headers = headers.lines().filter_map(|line| line.split_once(':'));
        let headers = headers.map(|(name, value)| (name.trim().to_lowercase(), value.trim().to_string())).collect();
        let blob = self.wants_blob.then(|| self.request.response().ok()?.dyn_into().ok()).flatten();
        let text = if self.wants_blob { None } else { self.request.response_text().ok().flatten() };
        Outcome::Reply(Reply { status, headers, text: text.unwrap_or_default().into(), blob })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.request.set_onloadend(None);
        self.request.set_ontimeout(None);
        if !self.over.get() {
            let _ = self.request.abort();
        }
    }
}
