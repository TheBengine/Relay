// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/transport/RestTransport.ts

use super::transport::{self, Body, Outcome, Outgoing, Reply};
use super::{pacing, sudo, Error, Kind};
use crate::abort::Abort;
use crate::account_work::{self, Suspension, Ticket};
use crate::timers::{random, sleep};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};
use std::fmt::Display;
use std::rc::Rc;
use view::Str;

const RETRYABLE: &[u16] = &[502, 504, 507, 522, 523, 524, 598, 599];
const UNPACED: &str = "/reports/";
const CAPTCHA_SOLVES: u32 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Strict,
    AutoRetry,
    Silent,
}

/// `path` begins with `/` and is inside the server's API; a whole address (`https://...`) also works.
pub fn get(path: impl Into<String>) -> Request {
    Request::new(Method::Get, path)
}
pub fn post(path: impl Into<String>) -> Request {
    Request::new(Method::Post, path)
}
pub fn put(path: impl Into<String>) -> Request {
    Request::new(Method::Put, path)
}
pub fn patch(path: impl Into<String>) -> Request {
    Request::new(Method::Patch, path)
}
pub fn delete(path: impl Into<String>) -> Request {
    Request::new(Method::Delete, path)
}

/// One request; nothing is sent before one of the `async` functions at the end is awaited.
#[must_use = "end it with `.send()`, `.done()`, `.reply()` or `.blob_reply()` and await it"]
#[derive(Clone)]
pub struct Request {
    method: Method,
    path: String,
    query: Vec<(String, String)>,
    body: Body,
    headers: Vec<(String, String)>,
    reason: Option<Str>,
    authorized: bool,
    wants_blob: bool,
    mode: Mode,
    timeout: u32,
    retries: u32,
    abort: Option<Abort>,
    progress: Option<Rc<dyn Fn(f64, Option<f64>)>>,
    says_blocked: bool,
    within: Option<Suspension>,
}

impl Request {
    pub fn new(method: Method, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            query: Vec::new(),
            body: Body::Empty,
            headers: Vec::new(),
            reason: None,
            authorized: true,
            wants_blob: false,
            mode: Mode::Strict,
            timeout: 0,
            retries: 0,
            abort: None,
            progress: None,
            says_blocked: true,
            within: None,
        }
    }

    /// Replaces an earlier value of the same name.
    pub fn query(mut self, name: &str, value: impl Display) -> Self {
        self.query.retain(|(known, _)| known != name);
        self.query.push((name.into(), value.to_string()));
        self
    }
    pub fn query_if(self, name: &str, value: Option<impl Display>) -> Self {
        match value {
            Some(value) => self.query(name, value),
            None => self,
        }
    }
    pub fn json(mut self, body: &(impl Serialize + ?Sized)) -> Self {
        self.body = match serde_json::to_value(body) {
            Ok(value) => Body::Json(plain_numbers(value)),
            Err(error) => Body::Unwritable(error.to_string()),
        };
        self
    }
    pub fn form(mut self, form: web_sys::FormData) -> Self {
        self.body = Body::Form(form);
        self
    }
    pub fn blob(mut self, blob: web_sys::Blob) -> Self {
        self.body = Body::Blob(blob);
        self
    }
    /// For the audit log.
    pub fn reason(mut self, reason: Option<impl Into<Str>>) -> Self {
        self.reason = reason.map(Into::into).filter(|reason: &Str| !reason.is_empty());
        self
    }
    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
    pub fn without_auth(mut self) -> Self {
        self.authorized = false;
        self
    }
    pub fn timeout(mut self, ms: u32) -> Self {
        self.timeout = ms;
        self
    }
    /// Tries this many times more when no answer comes or a server in between has a fault.
    pub fn retries(mut self, times: u32) -> Self {
        self.retries = times;
        self
    }
    /// Waits and tries again after "too many requests", within [`Request::retries`].
    pub fn auto_retry(mut self) -> Self {
        self.mode = Mode::AutoRetry;
        self
    }
    /// With [`Request::reply`]: any answer is a reply and not an error.
    pub fn silent(mut self) -> Self {
        self.mode = Mode::Silent;
        self
    }
    pub fn abort(mut self, abort: &Abort) -> Self {
        self.abort = Some(abort.clone());
        self
    }
    /// Bytes sent, and how many there are if that is known.
    pub fn on_progress(mut self, run: impl Fn(f64, Option<f64>) + 'static) -> Self {
        self.progress = Some(Rc::new(run));
        self
    }
    /// The caller shows "this was blocked" itself.
    pub fn without_blocked_modal(mut self) -> Self {
        self.says_blocked = false;
        self
    }
    /// As a part of signing in, out or over to another account.
    pub fn within(mut self, suspension: Suspension) -> Self {
        self.within = Some(suspension);
        self
    }

    pub async fn send<T: DeserializeOwned>(self) -> Result<T, Error> {
        self.send_with_reply().await.map(|(body, _)| body)
    }

    /// For those who read the headers too.
    pub async fn send_with_reply<T: DeserializeOwned>(self) -> Result<(T, Reply), Error> {
        let (method, path) = (self.method, self.path.clone());
        let reply = self.reply().await?;
        // 204 reads as `()` or `Option`.
        let text = if reply.text.is_empty() { "null" } else { &*reply.text };
        match serde_json::from_str(text) {
            Ok(body) => Ok((body, reply)),
            Err(error) => Err(Error::unreadable(method, &path, reply, error.to_string())),
        }
    }

    /// When the answer does not matter, only that it worked.
    pub async fn done(self) -> Result<(), Error> {
        self.reply().await.map(drop)
    }

    pub async fn blob_reply(mut self) -> Result<web_sys::Blob, Error> {
        self.wants_blob = true;
        let (method, path) = (self.method, self.path.clone());
        let mut reply = self.reply().await?;
        reply.blob.take().ok_or_else(|| Error::unreadable(method, &path, reply, "no content".into()))
    }

    pub async fn reply(self) -> Result<Reply, Error> {
        let ticket = match self.within {
            Some(suspension) => suspension.begin(),
            None => account_work::begin().ok_or_else(|| self.error(Kind::AccountChanged))?,
        };
        let result = self.with_sudo(&ticket).await;
        match result {
            Err(error) if error.kind == Kind::Aborted && ticket.is_stale() => Err(self.error(Kind::AccountChanged)),
            result => result,
        }
    }

    fn error(&self, kind: Kind) -> Error {
        Error::new(kind, self.method, &self.path)
    }

    /// Asks the person to confirm who they are when the server wants it; twice more when it was wrong.
    async fn with_sudo(&self, ticket: &Ticket) -> Result<Reply, Error> {
        let mut request = self.clone();
        let mut asked = 0;
        loop {
            let error = match request.with_retries(ticket, asked > 0).await {
                Ok(reply) => return Ok(reply),
                Err(error) => error,
            };
            let Some(sudo) = sudo::sudo() else { return Err(error) };
            let wrong = asked > 0 && sudo::is_wrong_proof(&error, request.body.json());
            if !wrong && !(sudo::is_required(&error) && asked < 2) {
                if asked > 0 {
                    sudo.settled();
                }
                return Err(error);
            }
            if asked > 0 {
                sudo.failed(&error);
            } else {
                sudo.invalidate();
            }
            let answer = ticket.abort.race(sudo.prompt(self.method, &self.path, &error)).await;
            let Some(more) = answer.ok_or_else(|| self.error(Kind::AccountChanged))? else { return Err(error) };
            request.body = self.body.with(more).ok_or(error)?;
            // A wrong proof does not use up the second try.
            asked = if wrong { 1 } else { asked + 1 };
        }
    }

    async fn with_retries(&self, ticket: &Ticket, sudo_applied: bool) -> Result<Reply, Error> {
        // Dropping the attempts ends the request that is on its way.
        let attempts = ticket.abort.race(self.attempts(ticket, sudo_applied));
        let result = match &self.abort {
            Some(own) => own.race(attempts).await.flatten(),
            None => attempts.await,
        };
        result.unwrap_or_else(|| Err(self.error(Kind::Aborted)))
    }

    async fn attempts(&self, ticket: &Ticket, sudo_applied: bool) -> Result<Reply, Error> {
        let key = (!self.path.starts_with(UNPACED)).then(|| format!("{} {}", self.method.name(), self.path));
        let refused = |reply| Err(Error::refused(self.method, &self.path, reply));
        let mut captcha = None;
        let (mut attempt, mut solves) = (0, 0);
        loop {
            if ticket.is_stale() {
                return Err(self.error(Kind::AccountChanged));
            }
            if self.retries > 0 {
                transport::until_online().await;
            }
            if let Some(wait) = key.as_deref().and_then(pacing::waiting) {
                match self.mode {
                    Mode::AutoRetry => sleep(wait.left()).await,
                    Mode::Silent => return Ok(wait.reply()),
                    Mode::Strict => return refused(wait.reply()),
                }
            }
            let outgoing = self.compose(captcha.take())?;
            let authorized = outgoing.is_authorized();
            let again = attempt < self.retries;
            let wait = match transport::send(outgoing).await {
                Outcome::None(kind) if !again => return Err(self.error(kind)),
                Outcome::None(_) if !transport::is_online() => {
                    transport::until_online().await;
                    0.0
                }
                Outcome::None(_) => backoff(attempt),
                Outcome::Reply(reply) if reply.status == 429 => {
                    let ms = pacing::note(key.as_deref(), &reply);
                    match self.mode {
                        Mode::Silent => return Ok(reply),
                        Mode::AutoRetry if again => ms,
                        _ => return refused(reply),
                    }
                }
                Outcome::Reply(reply) => {
                    if let Some(solving) = (solves < CAPTCHA_SOLVES).then(|| sudo::captcha(&reply)).flatten() {
                        solves += 1;
                        captcha = solving.await;
                        if captcha.is_some() {
                            attempt = 0;
                            continue;
                        }
                    }
                    if RETRYABLE.contains(&reply.status) && again {
                        backoff(attempt)
                    } else {
                        if reply.status == 403 {
                            transport::tell_refused(&reply, authorized, self.says_blocked);
                        }
                        if !reply.is_ok() && self.mode != Mode::Silent {
                            return refused(reply);
                        }
                        keep_proof(&reply, sudo_applied);
                        return Ok(reply);
                    }
                }
            };
            sleep(wait).await;
            attempt += 1;
        }
    }

    fn compose(&self, captcha: Option<String>) -> Result<Outgoing, Error> {
        if let Body::Unwritable(why) = &self.body {
            crate::log::Logger::new("RestClient").error(format!("a body cannot be written: {why}"));
            return Err(self.error(Kind::Unreadable));
        }
        let target = transport::target(&self.path).ok_or_else(|| self.error(Kind::NoServer))?;
        let mut headers: Vec<(String, String)> = Vec::new();
        let mut set = |name: &str, value: String| {
            headers.retain(|(known, _)| !known.eq_ignore_ascii_case(name));
            headers.push((name.into(), value));
        };
        if target.is_own {
            set("X-Fluxer-Features", "view_channel_members_permission,channel_threads,stage_channels,polls".into());
            set("X-Fluxer-Capabilities", "guild_visits,gift_links".into());
        }
        if self.body.json().is_some() {
            set("Content-Type", "application/json".into());
        }
        if let Some(reason) = &self.reason {
            set("X-Audit-Log-Reason", base::text::encode_uri_component(reason));
        }
        if target.is_own {
            if let Some(token) = self.authorized.then(transport::token).flatten() {
                set("Authorization", token.to_string());
            }
            if let Some(proof) = sudo::sudo().and_then(|sudo| sudo.token()) {
                set(PROOF, proof.to_string());
            }
        }
        for (name, value) in &self.headers {
            set(name, value.clone());
        }
        if let Some(token) = captcha {
            set("X-Captcha-Token", token);
        }
        let mut url = target.url;
        for (name, value) in &self.query {
            url.push(if url.contains('?') { '&' } else { '?' });
            url += &format!("{}={}", form_encode(name), form_encode(value));
        }
        let (body, progress) = (self.body.clone(), self.progress.clone());
        Ok(Outgoing { method: self.method, path: self.path.clone(), url, headers, body, wants_blob: self.wants_blob, timeout: self.timeout, progress })
    }
}

const PROOF: &str = "x-fluxer-sudo-mode-jwt";

fn keep_proof(reply: &Reply, sudo_applied: bool) {
    let Some(sudo) = sudo::sudo() else { return };
    match reply.header(PROOF) {
        Some(proof) => sudo.set_token(Some(proof.to_string().into())),
        None if sudo_applied => sudo.set_token(None),
        None => {}
    }
}

fn backoff(attempt: u32) -> f64 {
    let target = (1000.0 * 2f64.powi(attempt.min(16) as i32)).min(30_000.0);
    (target + (random() * 2.0 - 1.0) * target * 0.25).floor().max(0.0)
}

/// As `URLSearchParams` writes it.
fn form_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'*' | b'-' | b'.' | b'_' => encoded.push(byte.into()),
            b' ' => encoded.push('+'),
            _ => encoded += &format!("%{byte:02X}"),
        }
    }
    encoded
}

impl Body {
    pub fn json(&self) -> Option<&Value> {
        match self {
            Body::Json(value) => Some(value),
            _ => None,
        }
    }

    /// With more in it; `None` when it is no object.
    fn with(&self, more: Map<String, Value>) -> Option<Self> {
        match self {
            Body::Empty | Body::Json(Value::Null) => Some(Body::Json(more.into())),
            Body::Json(Value::Object(own)) => {
                let mut all = own.clone();
                all.extend(more);
                Some(Body::Json(all.into()))
            }
            _ => None,
        }
    }
}

/// JavaScript has one kind of number and writes `1`, never `1.0`; the server may insist on it.
fn plain_numbers(value: Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(float) if number.is_f64() && float.fract() == 0.0 && float.abs() < 9e15 => Value::from(float as i64),
            _ => Value::Number(number),
        },
        Value::Array(all) => all.into_iter().map(plain_numbers).collect(),
        Value::Object(all) => Value::Object(all.into_iter().map(|(key, value)| (key, plain_numbers(value))).collect()),
        other => other,
    }
}
