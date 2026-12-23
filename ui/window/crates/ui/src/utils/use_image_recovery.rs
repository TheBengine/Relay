// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useImageRecovery.ts

use super::image_cache_utils::{await_image, has_failed_image, load_image, report_image_error};
use view::prelude::*;

pub struct ImageRecovery {
    pub failed: bool,
    /// For `onError` of the picture.
    pub report_error: Callback,
}

/// Forgets by itself that the picture failed, once it can be loaded.
pub fn use_image_recovery(src: Str) -> ImageRecovery {
    let failed_src = use_state(|| has_failed_image(&src).then(|| src.clone()));
    let failed = !src.is_empty() && failed_src.with(|failed| failed.as_ref() == Some(&src));
    use_effect(
        src.clone(),
        with!((src) move || {
            if has_failed_image(&src) {
                failed_src.set(Some(src));
            }
        }),
    );
    use_effect(
        (failed, src.clone()),
        with!((src) move || {
            failed.then(|| {
                await_image(&src.clone(), move || {
                    if untracked(|| failed_src.with(|failed| failed.as_ref() == Some(&src))) {
                        failed_src.set(None);
                    }
                })
            })
        }),
    );
    let report_error = use_callback(
        src.clone(),
        with!((src) move |()| {
            report_image_error(&src);
            failed_src.set(Some(src.clone()));
        }),
    );
    ImageRecovery { failed, report_error }
}

/// The address once it is known not to fail; for `background-image`, which tells nobody.
pub fn use_recovering_background_image_url(src: Str) -> Option<Str> {
    let ImageRecovery { failed, report_error } = use_image_recovery(src.clone());
    use_effect(
        (failed, report_error.clone(), src.clone()),
        with!((src) move || {
            (!failed && !src.is_empty()).then(|| load_image(&src, || (), move || report_error.run()))
        }),
    );
    (!failed && !src.is_empty()).then_some(src)
}
