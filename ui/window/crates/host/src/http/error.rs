// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/types/EndpointError.ts and relay/host/RelayReasons.ts

use super::{Method, Reply};
use crate::timers::now;
use serde_json::Value;
use std::cell::RefCell;
use std::fmt;
use std::ops::Deref;
use std::rc::Rc;
use view::Str;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The server answered with a status that is not 2xx, or this window waits because it was asked too often (429).
    Refused,
    /// No answer.
    Network,
    Timeout,
    /// [`super::Abort::abort`] was called.
    Aborted,
    /// The account changed while the request ran.
    AccountChanged,
    /// The answer has another form than expected.
    Unreadable,
    /// The window does not know its server yet.
    NoServer,
}

/// Why a request did not work. The fields are those of [`Refusal`].
#[derive(Clone)]
pub struct Error(Rc<Refusal>);

#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub kind: Kind,
    pub method: Method,
    pub path: String,
    /// 0 when no answer came.
    pub status: u16,
    /// The server's name for the reason, see [`base::constants`].
    pub code: Option<Str>,
    pub message: Option<Str>,
    /// Seconds.
    pub retry_after: Option<f64>,
    pub body: Option<Value>,
    pub reply: Option<Reply>,
}

impl Deref for Error {
    type Target = Refusal;
    fn deref(&self) -> &Refusal {
        &self.0
    }
}

/// A request that was never made because the window knows it cannot work.
impl Default for Error {
    fn default() -> Self {
        Self::new(Kind::Aborted, Method::Get, "")
    }
}

impl PartialEq for Error {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Error {
    pub(super) fn new(kind: Kind, method: Method, path: &str) -> Self {
        let path = path.into();
        Self(Rc::new(Refusal { kind, method, path, status: 0, code: None, message: None, retry_after: None, body: None, reply: None }))
    }

    /// For tests: what a request gives when the server answers like this.
    pub fn from_reply(reply: Reply) -> Self {
        Self::refused(Method::Get, "", reply)
    }

    pub(super) fn unreadable(method: Method, path: &str, reply: Reply, why: String) -> Self {
        let mut refusal = Refusal { status: reply.status, message: Some(why.into()), reply: Some(reply), ..(*Self::new(Kind::Unreadable, method, path).0).clone() };
        refusal.body = None;
        Self(Rc::new(refusal))
    }

    pub(super) fn refused(method: Method, path: &str, reply: Reply) -> Self {
        let body = reply.json();
        let text = |name: &str| body.as_ref()?.get(name)?.as_str().map(|text| Str::from(text.to_string()));
        let (code, message) = (text("code"), text("message"));
        note_refusal(method, reply.status, code.as_deref(), message.as_deref());
        let retry_after = body.as_ref().and_then(|body| body.get("retry_after")?.as_f64()).or_else(|| reply.retry_after());
        Self(Rc::new(Refusal {
            kind: Kind::Refused,
            method,
            path: path.into(),
            status: reply.status,
            code,
            message,
            retry_after,
            body,
            reply: Some(reply),
        }))
    }

    /// The server's words, or what went wrong; for the log.
    pub fn text(&self) -> Str {
        self.message.clone().unwrap_or_else(|| self.to_string().into())
    }

    /// The person or the window gave it up, so nothing has to be said.
    pub fn is_aborted(&self) -> bool {
        matches!(self.kind, Kind::Aborted | Kind::AccountChanged)
    }

    pub fn has_code(&self, code: &str) -> bool {
        self.code.as_deref() == Some(code)
    }

    /// What is wrong with the fields of a form: path and message. (`errors` is a list of `{path, message}`.)
    pub fn field_errors(&self) -> Vec<(Str, Str)> {
        let errors = self.body.as_ref().and_then(|body| body.get("errors")?.as_array());
        let text = |error: &Value, name: &str| error.get(name)?.as_str().map(|text| Str::from(text.to_string()));
        let field = |error| Some((text(error, "path").or_else(|| text(error, "field"))?, text(error, "message").unwrap_or_default()));
        errors.into_iter().flatten().filter_map(field).collect()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(to, "[{}] {} ", self.status, self.method.name())?;
        for part in self.path.split_inclusive('/') {
            let id = part.trim_end_matches('/');
            if id.len() >= 5 && id.bytes().all(|byte| byte.is_ascii_digit()) {
                write!(to, ":id{}", &part[id.len()..])?;
            } else {
                to.write_str(part)?;
            }
        }
        match (&self.code, self.kind) {
            (Some(code), _) => write!(to, " ({code})"),
            (None, Kind::Refused) => Ok(()),
            (None, kind) => write!(to, " ({kind:?})"),
        }
    }
}
impl fmt::Debug for Error {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(to, "{self}")
    }
}
impl std::error::Error for Error {}

const REASON_IS_FRESH: f64 = 2000.0;
thread_local! { static LAST_REASON: RefCell<Option<(Str, f64)>> = const { RefCell::new(None) }; }

fn note_refusal(method: Method, status: u16, code: Option<&str>, message: Option<&str>) {
    let Some(message) = message.map(str::trim) else { return };
    let says_nothing = message.is_empty() || message.eq_ignore_ascii_case("invalid form body");
    // Answers about the page's own requests say nothing to a person.
    if method == Method::Get || !(400..600).contains(&status) || says_nothing || matches!(code, Some("UNKNOWN_ROUTE" | "UNKNOWN_MEDIA")) {
        return;
    }
    LAST_REASON.replace(Some((message.to_string().into(), now())));
}

/// Relay says why it refused something. That sentence, if it just came, in place of a text that gives no reason
/// ("Something went wrong"); any other text unchanged.
pub fn with_relay_reason(text: Str) -> Str {
    let lower = text.to_lowercase();
    let says_nothing = lower.contains("something went wrong")
        || lower.contains("try again")
        || ["failed to ", "couldn't ", "couldn’t "].iter().any(|start| lower.starts_with(start));
    let last = LAST_REASON.with_borrow(Clone::clone);
    match last {
        Some((reason, at)) if says_nothing && (0.0..=REASON_IS_FRESH).contains(&(now() - at)) => reason,
        _ => text,
    }
}
