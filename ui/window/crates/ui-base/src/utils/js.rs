// SPDX-License-Identifier: AGPL-3.0-or-later

//! Functions of JavaScript whose odd rules matter here.

/// `parseInt(text, 10)`; `None` for `NaN`.
pub fn parse_int(text: &str) -> Option<f64> {
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    digits.get(..end)?.parse::<f64>().ok().map(|number| sign * number)
}

/// `Math.round`: halves go up, also below zero.
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `performance.now()`.
pub fn now() -> f64 {
    view::dom::window().performance().map_or(0.0, |performance| performance.now())
}

/// `["a", "b"]`.
pub fn strings(all: &[&str]) -> js_sys::Array {
    all.iter().copied().map(wasm_bindgen::JsValue::from_str).collect()
}
