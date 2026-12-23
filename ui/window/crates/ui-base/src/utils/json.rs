// SPDX-License-Identifier: AGPL-3.0-or-later

//! `JSON` of the browser, for the settings that both windows read.

use view::js_sys::{Reflect, JSON};
use view::prelude::*;

pub fn parse(text: &str) -> Option<JsValue> {
    JSON::parse(text).ok()
}

pub fn stringify(value: &JsValue) -> String {
    JSON::stringify(value).ok().and_then(|text| text.as_string()).unwrap_or_default()
}

/// Text as a JSON string, with the quotes.
pub fn quoted(text: &str) -> String {
    stringify(&text.into())
}

/// `isRecord(value) ? value[name] : undefined`; `None` also when it is `undefined`.
pub fn field(value: &JsValue, name: &str) -> Option<JsValue> {
    if !is_record(value) {
        return None;
    }
    Reflect::get(value, &name.into()).ok().filter(|field| !field.is_undefined())
}

pub fn is_record(value: &JsValue) -> bool {
    value.is_object() && !view::js_sys::Array::is_array(value)
}

pub fn bool_field(value: &JsValue, name: &str) -> Option<bool> {
    field(value, name)?.as_bool()
}
pub fn number_field(value: &JsValue, name: &str) -> Option<f64> {
    field(value, name)?.as_f64()
}
pub fn text_field(value: &JsValue, name: &str) -> Option<String> {
    field(value, name)?.as_string()
}
