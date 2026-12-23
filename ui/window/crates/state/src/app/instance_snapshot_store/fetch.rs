// SPDX-License-Identifier: AGPL-3.0-or-later

use base::Str;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

pub(crate) struct Fetched {
    pub status: u16,
    pub text: String,
    pub content_type: Option<Str>,
    pub etag: Option<Str>,
    pub last_modified: Option<Str>,
}

fn told(error: &JsValue) -> Str {
    error.dyn_ref::<js_sys::Error>().map(|error| String::from(error.message())).unwrap_or_default().into()
}

/// A request to any address without a word of who asks; what belongs to the API goes through `host::http`.
pub(crate) async fn fetch_text(url: &str, headers: &[(&str, Str)], timeout_ms: u32) -> Result<Fetched, Str> {
    let given = web_sys::Headers::new().map_err(|error| told(&error))?;
    for (name, value) in headers {
        given.set(name, value).map_err(|error| told(&error))?;
    }
    let init = web_sys::RequestInit::new();
    init.set_headers(&given);
    init.set_credentials(web_sys::RequestCredentials::Omit);
    init.set_signal(Some(&web_sys::AbortSignal::timeout_with_u32(timeout_ms)));
    let more = [("cache", "no-store"), ("redirect", "error"), ("referrerPolicy", "no-referrer")];
    for (name, value) in more {
        js_sys::Reflect::set(&init, &name.into(), &value.into()).map_err(|error| told(&error))?;
    }
    let answer = JsFuture::from(view::dom::window().fetch_with_str_and_init(url, &init)).await.map_err(|error| told(&error))?;
    let answer: web_sys::Response = answer.unchecked_into();
    let header = |name: &str| answer.headers().get(name).ok().flatten().map(Str::from);
    let text = answer.text().map_err(|error| told(&error))?;
    let text = JsFuture::from(text).await.map_err(|error| told(&error))?.as_string().unwrap_or_default();
    Ok(Fetched {
        status: answer.status(),
        text,
        content_type: header("Content-Type"),
        etag: header("ETag"),
        last_modified: header("Last-Modified"),
    })
}
