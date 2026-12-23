// STUB until the real one lands from the connection thread.
use base::Str;
use serde::{de::DeserializeOwned, Serialize};
use std::rc::Rc;

#[derive(Clone, Debug, Default)]
pub struct Failure {
    /// 0 without an answer.
    pub status: u16,
    pub code: Option<Str>,
    pub message: Str,
    /// Seconds.
    pub retry_after: Option<f64>,
    pub body: Option<serde_json::Value>,
}
#[derive(Clone, Debug, Default)]
pub struct Error(Rc<Failure>);
impl std::ops::Deref for Error {
    type Target = Failure;
    fn deref(&self) -> &Failure {
        &self.0
    }
}
impl Error {
    pub fn is_aborted(&self) -> bool {
        false
    }
    pub fn has_code(&self, code: &str) -> bool {
        self.code.as_deref() == Some(code)
    }
}
#[derive(Clone, Debug, Default)]
pub struct Reply {
    pub status: u16,
    pub text: Str,
}
#[derive(Clone, Default)]
pub struct Abort;
impl Abort {
    pub fn new() -> Self {
        Self
    }
    pub fn abort(&self) {}
    pub fn is_aborted(&self) -> bool {
        false
    }
}
#[must_use]
pub struct Request;
pub fn get(_path: impl Into<Str>) -> Request {
    Request
}
pub fn post(_path: impl Into<Str>) -> Request {
    Request
}
pub fn put(_path: impl Into<Str>) -> Request {
    Request
}
pub fn patch(_path: impl Into<Str>) -> Request {
    Request
}
pub fn delete(_path: impl Into<Str>) -> Request {
    Request
}
impl Request {
    pub fn query(self, _name: &str, _value: impl std::fmt::Display) -> Self {
        self
    }
    pub fn query_if(self, _name: &str, _value: Option<impl std::fmt::Display>) -> Self {
        self
    }
    pub fn json(self, _body: &(impl Serialize + ?Sized)) -> Self {
        self
    }
    pub fn form(self, _form: web_sys::FormData) -> Self {
        self
    }
    pub fn blob(self, _blob: web_sys::Blob) -> Self {
        self
    }
    /// For the audit log.
    pub fn reason(self, _reason: Option<impl Into<Str>>) -> Self {
        self
    }
    pub fn header(self, _name: &str, _value: &str) -> Self {
        self
    }
    pub fn without_auth(self) -> Self {
        self
    }
    pub fn timeout(self, _ms: i32) -> Self {
        self
    }
    pub fn retries(self, _n: u32) -> Self {
        self
    }
    pub fn auto_retry(self) -> Self {
        self
    }
    /// Failures are not logged.
    pub fn silent(self) -> Self {
        self
    }
    pub fn abort(self, _by: &Abort) -> Self {
        self
    }
    pub fn on_progress(self, _tell: impl Fn(f64, f64) + 'static) -> Self {
        self
    }
    pub async fn send<T: DeserializeOwned>(self) -> Result<T, Error> {
        Err(Error::default())
    }
    /// The answer is not read.
    pub async fn done(self) -> Result<(), Error> {
        Err(Error::default())
    }
    pub async fn reply(self) -> Result<Reply, Error> {
        Err(Error::default())
    }
}
impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        Self(Rc::new(failure))
    }
}

/// STUB. Where the API is (`http.configure`), as the server's description says it; `None` while there is none.
pub fn configure(_base_url: Option<&str>, _api_version: u32) {}
