// SPDX-License-Identifier: AGPL-3.0-or-later
// From the web part of fluxer_app/src/features/ui/utils/NativeUtils.ts

use view::prelude::*;

/// `NativeUtils.openExternalUrl`, without what the desktop window and signed attachments add.
pub fn open_external_url(url: &str) {
    const BLOCKED: [&str; 8] =
        ["file:", "javascript:", "vbscript:", "data:", "about:", "chrome:", "ms-cxh:", "ms-cxh-full:"];
    let Ok(url) = web_sys::Url::new(url.trim()) else { return };
    if !BLOCKED.contains(&url.protocol().as_str()) {
        let _ = dom::window().open_with_url_and_target_and_features(&url.href(), "_blank", "noopener,noreferrer");
    }
}
