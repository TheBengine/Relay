// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/PlatformHelpers.ts

use view::prelude::*;

pub fn is_apple_platform() -> bool {
    let platform = dom::window().navigator().platform().unwrap_or_default();
    ["Mac", "iPod", "iPhone", "iPad"].iter().any(|name| platform.contains(name))
}

/// `NativePlatform` of features/ui/utils/NativeUtils.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NativePlatform {
    MacOs,
    Windows,
    Linux,
    Unknown,
}

/// `getNativePlatformSync`
pub fn native_platform() -> NativePlatform {
    let navigator = dom::window().navigator();
    let text = |of: &wasm_bindgen::JsValue, name: &str| js_sys::Reflect::get(of, &name.into()).ok();
    let told = text(&navigator, "userAgentData").filter(|data| data.is_object()).and_then(|data| text(&data, "platform"));
    let told = told.and_then(|name| name.as_string()).filter(|name| !name.is_empty());
    let name = told.or_else(|| navigator.platform().ok()).unwrap_or_default().to_lowercase();
    match name.as_str() {
        name if name.starts_with("mac") || name.starts_with("darwin") => NativePlatform::MacOs,
        name if name.starts_with("win") => NativePlatform::Windows,
        name if name.contains("linux") => NativePlatform::Linux,
        _ => NativePlatform::Unknown,
    }
}
