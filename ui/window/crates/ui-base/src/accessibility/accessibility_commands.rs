// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/commands/AccessibilityCommands.ts

use super::accessibility_settings::AccessibilityPatch;
use super::accessibility_store::accessibility;
use super::motion_preferences_machine::*;
use std::cell::RefCell;
use view::prelude::*;

/// `UserSettings`, as far as it is about pictures that move. Its owner gives it to [`connect_user_settings`].
#[derive(Clone)]
pub struct UserSettingsLink {
    pub animated_media: Callback<(), AnimatedMedia>,
    pub update: Callback<AnimatedMediaPatch>,
}

thread_local! {
    static USER_SETTINGS: RefCell<Option<UserSettingsLink>> = const { RefCell::new(None) };
}

pub fn connect_user_settings(link: UserSettingsLink) {
    USER_SETTINGS.set(Some(link));
}

/// What the settings come to now; also `UserSettings.getAnimateEmoji()` and its like: `motion_preferences().effective_animate_emoji()`.
pub fn motion_preferences() -> MotionPreferencesContext {
    let link = USER_SETTINGS.with_borrow(Clone::clone);
    MotionPreferencesContext::now(link.map(|link| link.animated_media.run()).unwrap_or_default())
}

fn apply(write: MotionPreferencesWrite) {
    if write.accessibility != AccessibilityPatch::default() {
        accessibility().update_settings(write.accessibility);
    }
    if write.media != AnimatedMediaPatch::default() {
        let link = USER_SETTINGS.with_borrow(Clone::clone);
        if let Some(link) = link {
            link.update.call(write.media);
        }
    }
}

pub fn request_animate_emoji(value: bool) {
    apply(motion_preferences().resolve_animate_emoji(value));
}
pub fn request_gif_auto_play(value: bool) {
    apply(motion_preferences().resolve_gif_auto_play(value));
}
pub fn request_animate_stickers(value: StickerAnimation) {
    apply(motion_preferences().resolve_animate_stickers(value));
}
