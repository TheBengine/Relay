// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/PlatformHelpers.ts

use view::prelude::*;

pub fn is_apple_platform() -> bool {
    let platform = dom::window().navigator().platform().unwrap_or_default();
    ["Mac", "iPod", "iPhone", "iPad"].iter().any(|name| platform.contains(name))
}
