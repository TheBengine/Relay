// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/usePlatformClasses.ts

use super::use_native_platform::NativePlatform;
use ui::theme::rem_from_px::clear_rem_scale;
use view::prelude::*;

/// `platform-web` always; Fluxer's own window would have `platform-native`.
pub fn use_platform_classes(platform: NativePlatform) {
    use_insertion_effect(platform, move || {
        let classes = dom::document().document_element()?.class_list();
        let platform = format!("platform-{}", platform.name());
        let _ = classes.add_2("platform-web", &platform);
        clear_rem_scale(None);
        Some(move || {
            let _ = classes.remove_2("platform-web", &platform);
            clear_rem_scale(None);
        })
    });
}
