// SPDX-License-Identifier: AGPL-3.0-or-later

//! `URL`, exactly as the browser reads addresses; `cargo test` uses a library with the same rules.

/// The parts of a `new URL(text)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    pub href: String,
    pub origin: String,
    pub protocol: String,
    pub hostname: String,
    pub pathname: String,
    pub search: String,
    pub hash: String,
}

#[cfg(target_arch = "wasm32")]
mod inner {
    use super::Address;

    fn parts(url: &web_sys::Url) -> Address {
        Address {
            href: url.href(),
            origin: url.origin(),
            protocol: url.protocol(),
            hostname: url.hostname(),
            pathname: url.pathname(),
            search: url.search(),
            hash: url.hash(),
        }
    }

    pub fn parse(text: &str) -> Option<Address> {
        web_sys::Url::new(text).ok().map(|url| parts(&url))
    }

    pub fn without_login(text: &str) -> Option<String> {
        let url = web_sys::Url::new(text).ok()?;
        url.set_username("");
        url.set_password("");
        Some(url.href())
    }

    pub fn decode_component(text: &str) -> Option<String> {
        js_sys::decode_uri_component(text).ok()?.as_string()
    }

    /// `/[\p{C}\p{Z}]/u.test(text)`.
    pub fn has_invisible(text: &str) -> bool {
        thread_local! {
            static INVISIBLE: js_sys::RegExp = js_sys::RegExp::new("[\\p{C}\\p{Z}]", "u");
        }
        INVISIBLE.with(|pattern| pattern.test(text))
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod inner {
    use super::Address;
    use url::Url;

    pub fn parse(text: &str) -> Option<Address> {
        let url = Url::parse(text).ok()?;
        let with = |mark: char, part: Option<&str>| match part {
            Some(part) if !part.is_empty() => format!("{mark}{part}"),
            _ => String::new(),
        };
        Some(Address {
            href: url.to_string(),
            origin: url.origin().ascii_serialization(),
            protocol: format!("{}:", url.scheme()),
            hostname: url.host_str().unwrap_or_default().to_owned(),
            pathname: url.path().to_owned(),
            search: with('?', url.query()),
            hash: with('#', url.fragment()),
        })
    }

    pub fn without_login(text: &str) -> Option<String> {
        let mut url = Url::parse(text).ok()?;
        let _ = url.set_username("");
        let _ = url.set_password(None);
        Some(url.to_string())
    }

    pub fn decode_component(text: &str) -> Option<String> {
        let mut bytes = Vec::with_capacity(text.len());
        let mut rest = text.as_bytes();
        while let Some((first, after)) = rest.split_first() {
            if *first == b'%' {
                let digits = std::str::from_utf8(after.get(..2)?).ok()?;
                bytes.push(u8::from_str_radix(digits, 16).ok()?);
                rest = &after[2..];
            } else {
                bytes.push(*first);
                rest = after;
            }
        }
        String::from_utf8(bytes).ok()
    }

    pub fn has_invisible(text: &str) -> bool {
        regex::Regex::new(r"[\p{C}\p{Z}]").expect("written above").is_match(text)
    }
}

pub use inner::*;

/// `decodeNonAsciiForDisplay`: `%C3%A6` is shown as `æ`, unless it stands for something invisible.
pub fn decode_non_ascii_for_display(url: &str) -> String {
    let bytes = url.as_bytes();
    let encoded_at = |at: usize| {
        bytes.get(at) == Some(&b'%')
            && bytes.get(at + 1).is_some_and(|b| matches!(b, b'8' | b'9' | b'a'..=b'f' | b'A'..=b'F'))
            && bytes.get(at + 2).is_some_and(u8::is_ascii_hexdigit)
    };
    let mut out = String::with_capacity(url.len());
    let (mut at, mut done) = (0, 0);
    while at < bytes.len() {
        if !encoded_at(at) {
            at += 1;
            continue;
        }
        let start = at;
        while encoded_at(at) {
            at += 3;
        }
        if let Some(decoded) = decode_component(&url[start..at]).filter(|decoded| !has_invisible(decoded)) {
            out.push_str(&url[done..start]);
            out.push_str(&decoded);
            done = at;
        }
    }
    out.push_str(&url[done..]);
    out
}
