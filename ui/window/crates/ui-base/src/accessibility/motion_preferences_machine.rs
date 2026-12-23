// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/state/MotionPreferencesMachine.ts (without the mobile layout)

use super::accessibility_settings::AccessibilityPatch;
use super::accessibility_store::accessibility;

/// `StickerAnimationOptions`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub enum StickerAnimation {
    #[default]
    AlwaysAnimate = 0,
    AnimateOnInteraction = 1,
    NeverAnimate = 2,
}
impl StickerAnimation {
    pub fn from_number(number: i64) -> Option<Self> {
        [Self::AlwaysAnimate, Self::AnimateOnInteraction, Self::NeverAnimate].into_iter().find(|one| *one as i64 == number)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum AnimatedMediaKind {
    Emoji,
    Gif,
    Sticker,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReducedMotionSource {
    System,
    Manual,
}

/// What the account's settings (`UserSettings`) say about pictures that move.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AnimatedMedia {
    pub animate_emoji: bool,
    pub gif_auto_play: bool,
    pub animate_stickers: StickerAnimation,
}
impl Default for AnimatedMedia {
    fn default() -> Self {
        Self { animate_emoji: true, gif_auto_play: true, animate_stickers: StickerAnimation::AlwaysAnimate }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MotionPreferencesContext {
    pub sync_with_system: bool,
    pub manual_reduced_motion: bool,
    pub system_reduced_motion: bool,
    pub media: AnimatedMedia,
    pub keep_animated_emoji: bool,
    pub keep_gif_auto_play: bool,
    pub keep_sticker_animation: bool,
}

/// Some of the account's settings to change.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct AnimatedMediaPatch {
    pub animate_emoji: Option<bool>,
    pub gif_auto_play: Option<bool>,
    pub animate_stickers: Option<StickerAnimation>,
}

/// What a choice changes: in the account's settings and in the accessibility settings.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct MotionPreferencesWrite {
    pub media: AnimatedMediaPatch,
    pub accessibility: AccessibilityPatch,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MotionPreferencesModel {
    pub reduced_motion: bool,
    pub reduced_motion_source: ReducedMotionSource,
    pub smooth_scrolling: bool,
    pub effective_animate_emoji: bool,
    pub effective_gif_auto_play: bool,
    pub effective_animate_stickers: StickerAnimation,
    pub emoji_overrides_reduced_motion: bool,
    pub gif_overrides_reduced_motion: bool,
    pub sticker_overrides_reduced_motion: bool,
}

impl MotionPreferencesContext {
    /// `UserSettings.getMotionPreferencesInput()`.
    pub fn now(media: AnimatedMedia) -> Self {
        let settings = accessibility();
        Self {
            sync_with_system: settings.sync_reduced_motion_with_system(),
            manual_reduced_motion: settings.reduced_motion_override().unwrap_or(false),
            system_reduced_motion: settings.system_reduced_motion(),
            media,
            keep_animated_emoji: settings.keep_animated_emoji_under_reduced_motion(),
            keep_gif_auto_play: settings.keep_gif_auto_play_under_reduced_motion(),
            keep_sticker_animation: settings.keep_sticker_animation_under_reduced_motion(),
        }
    }

    pub fn is_reduced(&self) -> bool {
        if self.sync_with_system { self.system_reduced_motion } else { self.manual_reduced_motion }
    }

    pub fn effective_animate_emoji(&self) -> bool {
        self.media.animate_emoji && (!self.is_reduced() || self.keep_animated_emoji)
    }

    pub fn effective_gif_auto_play(&self) -> bool {
        self.media.gif_auto_play && (!self.is_reduced() || self.keep_gif_auto_play)
    }

    pub fn effective_animate_stickers(&self) -> StickerAnimation {
        match self.media.animate_stickers {
            StickerAnimation::AlwaysAnimate if self.is_reduced() && !self.keep_sticker_animation => {
                StickerAnimation::AnimateOnInteraction
            }
            base => base,
        }
    }

    pub fn model(&self) -> MotionPreferencesModel {
        let reduced = self.is_reduced();
        MotionPreferencesModel {
            reduced_motion: reduced,
            reduced_motion_source: if self.sync_with_system {
                ReducedMotionSource::System
            } else {
                ReducedMotionSource::Manual
            },
            smooth_scrolling: !reduced,
            effective_animate_emoji: self.effective_animate_emoji(),
            effective_gif_auto_play: self.effective_gif_auto_play(),
            effective_animate_stickers: self.effective_animate_stickers(),
            emoji_overrides_reduced_motion: reduced && self.keep_animated_emoji && self.media.animate_emoji,
            gif_overrides_reduced_motion: reduced && self.keep_gif_auto_play && self.media.gif_auto_play,
            sticker_overrides_reduced_motion: reduced
                && self.keep_sticker_animation
                && self.media.animate_stickers == StickerAnimation::AlwaysAnimate,
        }
    }

    pub fn resolve_animate_emoji(&self, value: bool) -> MotionPreferencesWrite {
        let reduced = self.is_reduced();
        MotionPreferencesWrite {
            media: AnimatedMediaPatch { animate_emoji: (value || !reduced).then_some(value), ..Default::default() },
            accessibility: AccessibilityPatch {
                keep_animated_emoji_under_reduced_motion: reduced.then_some(value),
                ..Default::default()
            },
        }
    }

    pub fn resolve_gif_auto_play(&self, value: bool) -> MotionPreferencesWrite {
        let reduced = self.is_reduced();
        MotionPreferencesWrite {
            media: AnimatedMediaPatch { gif_auto_play: (value || !reduced).then_some(value), ..Default::default() },
            accessibility: AccessibilityPatch {
                keep_gif_auto_play_under_reduced_motion: reduced.then_some(value),
                ..Default::default()
            },
        }
    }

    pub fn resolve_animate_stickers(&self, value: StickerAnimation) -> MotionPreferencesWrite {
        MotionPreferencesWrite {
            media: AnimatedMediaPatch { animate_stickers: Some(value), ..Default::default() },
            accessibility: AccessibilityPatch {
                keep_sticker_animation_under_reduced_motion: self
                    .is_reduced()
                    .then_some(value == StickerAnimation::AlwaysAnimate),
                ..Default::default()
            },
        }
    }
}
