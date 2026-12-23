// SPDX-License-Identifier: AGPL-3.0-or-later

use std::future::Future;
use std::pin::Pin;

/// What an `async` function given to a component answers: `on_save: Callback<String, Work>`,
/// given as `|name: String| work(async move { ... })`.
pub type Work = Pin<Box<dyn Future<Output = ()>>>;

pub fn work(what: impl Future<Output = ()> + 'static) -> Work {
    Box::pin(what)
}
