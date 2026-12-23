// SPDX-License-Identifier: AGPL-3.0-or-later

use view::prelude::*;

/// `clientX` and `clientY` with their fractions, which pointer events have on
/// scaled screens and web-sys's `client_x()` cuts off.
pub fn client_point(event: &web::MouseEvent) -> (f64, f64) {
    let read = |name: &str| js_sys::Reflect::get(event, &name.into()).ok().and_then(|value| value.as_f64());
    (read("clientX").unwrap_or(0.0), read("clientY").unwrap_or(0.0))
}
