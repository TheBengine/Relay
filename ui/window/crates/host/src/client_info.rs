// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/ClientInfo.ts, packages/desktop_ipc/src/DesktopLabels.ts and
// what the npm package bowser answers for the browsers that the window runs in

//! What the window runs in: for the server and for the line under the settings.

use crate::gateway::Geo;
use serde_json::{json, Value};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct ClientInfo {
    pub browser_name: Option<String>,
    pub browser_version: Option<String>,
    pub os_name: Option<String>,
    pub os_version: Option<String>,
    pub arch: Option<&'static str>,
}

pub fn client_info() -> ClientInfo {
    let (agent, platform) = browser();
    read(&agent, &platform)
}

/// The line that "copy" takes, such as `Stable Web 2.1.1, Windows NT 10.0 (x64), Microsoft Edge 143.0.0.0`.
pub fn build_line(channel: &str, version: &str, locale: &str) -> String {
    let info = client_info();
    let joined = |parts: [&Option<String>; 2]| {
        parts.into_iter().flatten().map(String::as_str).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
    };
    let arch = info.arch.map(|arch| format!(" ({arch})")).unwrap_or_default();
    let mut channel = channel.trim().to_lowercase();
    if let Some(first) = channel.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    let parts = [
        format!("{channel} Web {version}"),
        format!("{}{arch}", joined([&info.os_name, &info.os_version])).trim().to_string(),
        joined([&info.browser_name, &info.browser_version]),
        if locale.is_empty() { String::new() } else { format!("Locale {locale}") },
    ];
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ")
}

fn read(agent: &str, platform: &str) -> ClientInfo {
    let version = |mark: &str| {
        let (_, rest) = agent.split_once(mark)?;
        let version: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        (!version.is_empty()).then_some(version)
    };
    let (browser_name, browser_version) = [
        ("Microsoft Edge", "Edg/"),
        ("Opera", "OPR/"),
        ("Firefox", "Firefox/"),
        ("Chrome", "HeadlessChrome/"),
        ("Chrome", "Chrome/"),
        ("Safari", "Version/"),
    ]
    .into_iter()
    .find_map(|(name, mark)| Some((Some(name.to_string()), Some(version(mark)?))))
    .unwrap_or_default();
    let (os_name, os_version) = if agent.contains("Windows") {
        (Some("Windows"), version("Windows NT ").map(|version| format!("NT {version}")))
    } else if agent.contains("Android") {
        (Some("Android"), version("Android "))
    } else if let Some((_, rest)) = agent.split_once("Mac OS X ") {
        let version: String = rest.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '_' | '.')).collect();
        (Some("macOS"), Some(version.replace('_', ".")))
    } else if agent.contains("Linux") {
        (Some("Linux"), None)
    } else {
        (None, None)
    };
    let mac = platform.to_ascii_lowercase().starts_with("mac") || agent.contains("Mac OS X");
    let arch = architecture(agent, mac).or_else(|| architecture(platform, mac));
    ClientInfo { browser_name, browser_version, os_name: os_name.map(Into::into), os_version, arch }
}

/// A Mac says that it is an Intel one even when it is not, so nothing is said there.
fn architecture(text: &str, mac: bool) -> Option<&'static str> {
    let text = text.to_ascii_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').collect();
    let any = |names: &[&str]| words.iter().any(|word| names.contains(word));
    if any(&["arm64", "aarch64", "armv8", "arm64e"]) {
        Some("arm64")
    } else if any(&["arm", "armv7", "armv6"]) {
        Some("arm")
    } else if any(&["x86_64", "x64", "amd64", "win64", "wow64"]) && !mac {
        Some("x64")
    } else if any(&["x86", "i386", "i486", "i586", "i686"]) {
        Some("x86")
    } else {
        None
    }
}

/// `properties` of IDENTIFY.
pub(crate) fn gateway_properties(geo: &Geo) -> Value {
    let info = client_info();
    let (agent, _) = browser();
    let locale = language();
    let known = |value: &Option<String>| value.clone().unwrap_or_else(|| "unknown".into());
    let mut properties = json!({
        "os": known(&info.os_name),
        "os_version": info.os_version.clone().unwrap_or_default(),
        "browser": known(&info.browser_name),
        "browser_version": info.browser_version.unwrap_or_default(),
        "device": info.arch.unwrap_or("unknown"),
        "system_locale": locale,
        "locale": locale,
        "user_agent": agent,
        "build_version": option_env!("RELAY_WINDOW_VERSION").unwrap_or("dev"),
        "desktop_app_version": null,
        "desktop_app_channel": null,
        "desktop_arch": info.arch,
        "desktop_os": info.os_name,
        "e2ee_capable": can_encrypt_calls(),
    });
    for (name, value) in [("latitude", &geo.latitude), ("longitude", &geo.longitude)] {
        if let Some(value) = value.as_ref().filter(|value| !value.is_empty()) {
            properties[name] = json!(value);
        }
    }
    properties
}

#[cfg(target_arch = "wasm32")]
fn browser() -> (String, String) {
    let navigator = view::dom::window().navigator();
    (navigator.user_agent().unwrap_or_default(), navigator.platform().unwrap_or_default())
}
#[cfg(target_arch = "wasm32")]
fn language() -> String {
    view::dom::window().navigator().language().unwrap_or_default()
}
#[cfg(target_arch = "wasm32")]
fn can_encrypt_calls() -> bool {
    let window: wasm_bindgen::JsValue = view::dom::window().into();
    let of = |object: &wasm_bindgen::JsValue, name: &str| {
        js_sys::Reflect::get(object, &name.into()).ok().filter(|value| !value.is_undefined() && !value.is_null())
    };
    if of(&window, "Worker").is_none() || of(&window, "crypto").and_then(|crypto| of(&crypto, "subtle")).is_none() {
        return false;
    }
    let sender = of(&window, "RTCRtpSender").and_then(|sender| of(&sender, "prototype"));
    of(&window, "RTCRtpScriptTransform").is_some()
        || sender.is_some_and(|sender| js_sys::Reflect::has(&sender, &"createEncodedStreams".into()).unwrap_or(false))
}

#[cfg(not(target_arch = "wasm32"))]
fn browser() -> (String, String) {
    Default::default()
}
#[cfg(not(target_arch = "wasm32"))]
fn language() -> String {
    "en-GB".into()
}
#[cfg(not(target_arch = "wasm32"))]
fn can_encrypt_calls() -> bool {
    false
}

#[test]
fn webview() {
    let agent = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 \
                 Safari/537.36 Edg/143.0.0.0";
    let info = read(agent, "Win32");
    assert_eq!(info.browser_name.as_deref(), Some("Microsoft Edge"));
    assert_eq!(info.browser_version.as_deref(), Some("143.0.0.0"));
    assert_eq!((info.os_name.as_deref(), info.os_version.as_deref()), (Some("Windows"), Some("NT 10.0")));
    assert_eq!(info.arch, Some("x64"));
}
