// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/utils/RouterUtils.ts and features/platform/URLOriginUtils.ts

use crate::history::history;
use std::cell::RefCell;
use std::rc::Rc;
use view::dom;
use wasm_bindgen::JsValue;
use web_sys::Url;

thread_local! { static INTERCEPT: RefCell<Option<Rc<dyn Fn(&str) -> bool>>> = const { RefCell::new(None) }; }

/// `ChannelNavigationGuard` of `state`: channels that are a link open it instead of a page.
pub fn on_intercept(guard: impl Fn(&str) -> bool + 'static) {
    INTERCEPT.with(|kept| *kept.borrow_mut() = Some(Rc::new(guard)));
}
/// Has the guard dealt with this address itself?
pub fn intercept(path: &str) -> bool {
    INTERCEPT.with(|kept| kept.borrow().clone()).is_some_and(|guard| guard(path))
}

/// The address as seen from the root of this page.
pub fn document_url(input: &str) -> Result<Url, JsValue> {
    let here = dom::window().location().href()?;
    Url::new_with_base(input, &Url::new_with_base("/", &here)?.href())
}

pub(crate) fn path_of(url: &Url) -> String {
    url.pathname() + &url.search() + &url.hash()
}

pub fn get_current_path() -> String {
    path_of(&history().url())
}

fn go_to(path: &str, write: impl FnOnce(Url)) {
    if get_current_path() == path {
        return;
    }
    let Ok(url) = document_url(path) else { return };
    if !intercept(path) {
        write(url);
    }
}
pub fn transition_to(path: &str) {
    go_to(path, |url| history().push(url, JsValue::NULL));
}
pub fn replace_with(path: &str) {
    go_to(path, |url| history().replace(url, JsValue::NULL));
}
