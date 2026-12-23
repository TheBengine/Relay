// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/transport/RestTransport.ts and auth/altcha/CaptchaInterceptor.ts

//! Two things that may come between a request and its answer: "confirm it's you" and the sign-in check.

use super::{Error, Method, Reply};
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use view::Str;

pub type Later<T> = Pin<Box<dyn Future<Output = T>>>;

/// Asks the person to confirm who they are when the server wants it, and keeps the proof.
pub trait Sudo {
    fn token(&self) -> Option<Str>;
    fn set_token(&self, token: Option<Str>);
    fn invalidate(&self);
    /// What to add to the body (password, code, ...), or `None` when the person gives up.
    fn prompt(&self, method: Method, path: &str, why: &Error) -> Later<Option<Map<String, Value>>>;
    /// What the person gave was wrong; they are asked again.
    fn failed(&self, why: &Error);
    fn settled(&self);
}

type Solver = Rc<dyn Fn(&Reply) -> Option<Later<Option<String>>>>;

thread_local! {
    static SUDO: RefCell<Option<Rc<dyn Sudo>>> = const { RefCell::new(None) };
    static CAPTCHA: RefCell<Option<Solver>> = const { RefCell::new(None) };
}

/// The proof does not count any longer, as after a change of password.
pub fn forget_sudo() {
    if let Some(sudo) = sudo() {
        sudo.set_token(None);
    }
}

pub fn install_sudo(sudo: Rc<dyn Sudo>) {
    SUDO.replace(Some(sudo));
}

/// `solve` answers `None` when the reply is no challenge, otherwise the token that solves it (or `None` if it cannot).
pub fn install_captcha(solve: impl Fn(&Reply) -> Option<Later<Option<String>>> + 'static) {
    CAPTCHA.replace(Some(Rc::new(solve)));
}

pub(crate) fn sudo() -> Option<Rc<dyn Sudo>> {
    SUDO.with_borrow(Clone::clone)
}

pub(super) fn captcha(reply: &Reply) -> Option<Later<Option<String>>> {
    let solve = CAPTCHA.with_borrow(Clone::clone)?;
    (reply.status == 400).then(|| solve(reply)).flatten()
}

pub(super) fn is_required(error: &Error) -> bool {
    error.status == 403 && error.has_code("SUDO_MODE_REQUIRED")
}

/// Whether `error` is about what the person gave and not about the request itself.
pub(super) fn is_wrong_proof(error: &Error, sent: Option<&Value>) -> bool {
    if error.status != 400 {
        return false;
    }
    if matches!(error.code.as_deref(), Some("INVALID_SIGN_IN_CODE" | "SIGN_IN_CODE_EXPIRED" | "UNKNOWN_SIGN_IN_TICKET")) {
        return sent.and_then(|sent| sent.get("mfa_method")?.as_str()) == Some("email_code");
    }
    const FIELDS: &[&str] = &["password", "mfa_method", "mfa_code", "webauthn_response", "webauthn_challenge"];
    error.has_code("INVALID_FORM_BODY") && error.field_errors().iter().any(|(path, _)| FIELDS.contains(&&**path))
}
