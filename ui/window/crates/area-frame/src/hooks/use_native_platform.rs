// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useNativePlatform.ts
// and `guessPlatform` of features/ui/utils/NativeUtils.ts

// Relay's window is a page, not Electron: `isNative`, `isMacOS`, `isWindows` and `isLinux` are never true.

use js_sys::Reflect;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NativePlatform {
    MacOs,
    Windows,
    Linux,
    Unknown,
}
impl NativePlatform {
    /// As in the class `platform-linux`.
    pub fn name(self) -> &'static str {
        match self {
            Self::MacOs => "macos",
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::Unknown => "unknown",
        }
    }
}

fn normalize_platform(platform: &str) -> NativePlatform {
    let value = platform.to_lowercase();
    if value.starts_with("mac") || value.starts_with("darwin") {
        NativePlatform::MacOs
    } else if value.starts_with("win") {
        NativePlatform::Windows
    } else if value.contains("linux") {
        NativePlatform::Linux
    } else {
        NativePlatform::Unknown
    }
}

pub fn guess_platform() -> NativePlatform {
    let navigator = dom::window().navigator();
    let data = Reflect::get(&navigator, &"userAgentData".into()).ok();
    let from_data = data.and_then(|data| Reflect::get(&data, &"platform".into()).ok()?.as_string());
    let platform = from_data.filter(|platform| !platform.is_empty());
    normalize_platform(&platform.unwrap_or_else(|| navigator.platform().unwrap_or_default()))
}

pub fn use_native_platform() -> NativePlatform {
    use_state(guess_platform).get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platforms() {
        let names = ["MacIntel", "Win32", "Windows", "Linux x86_64", "", "Android"].map(|name| normalize_platform(name).name());
        assert_eq!(names, ["macos", "windows", "windows", "linux", "unknown", "unknown"]);
    }
}
