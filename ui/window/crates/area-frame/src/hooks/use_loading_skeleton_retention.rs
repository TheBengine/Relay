// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useLoadingSkeletonRetention.ts

use view::prelude::*;

const SKELETON_FADE_OUT_CLEANUP_MS: i32 = 200;

/// Keeps what was shown while loading until it has faded out. Second: for `onTransitionEnd` of it.
pub fn use_loading_skeleton_retention(should_show: bool) -> (bool, impl Fn(TransitionEvent) + Clone + 'static) {
    let retained = use_state(|| should_show);
    use_effect((retained.get(), should_show), move || {
        if should_show {
            retained.set(true);
            return None;
        }
        untracked(|| retained.get()).then(|| Timer::after(SKELETON_FADE_OUT_CLEANUP_MS, move || retained.set(false)))
    });
    let handle_transition_end = move |event: TransitionEvent| {
        let is_own = event.target().as_ref() == Some(event.current_target().as_ref());
        if !should_show && is_own && event.property_name() == "opacity" {
            retained.set(false);
        }
    };
    (retained.get(), handle_transition_end)
}
