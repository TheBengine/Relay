// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/state/Accessibility.ts

use super::accessibility_settings::{AccessibilityPatch, AccessibilitySettings, Observed, DEFAULT_FONT_SIZE_PX};
use super::accessibility_storage::{self as stored, MotionSettings};
use super::message_group_spacing::{migrate_legacy_message_group_spacing, DEFAULT_MESSAGE_GUTTER_PX};
use super::motion_preferences_machine::AnimatedMediaKind;
use crate::state::storage::{self, Source};
use crate::utils::app_zoom::apply_app_zoom;
use view::prelude::*;

rx::store! {
    /// The settings of the account and of this device. One getter for each field of [`AccessibilitySettings`];
    /// `accessibility().update_settings(AccessibilityPatch { font_size: Some(18.0), ..Default::default() })` changes them.
    /// The first use reads what this device kept and applies it to the page.
    pub fn accessibility() -> Accessibility = Accessibility::new();
}

pub struct Accessibility {
    pub(super) settings: Observed,
    system_reduced_motion: Obs<bool>,
    /// The account's CSS while this device does not follow it.
    server_custom_theme_css: Obs<Option<Str>>,
}

impl Accessibility {
    fn new() -> Self {
        let this = Self {
            settings: Observed::new(stored::read_settings()),
            system_reduced_motion: Obs::new(watch_system_motion()),
            server_custom_theme_css: Obs::new(None),
        };
        storage::subscribe(Some(stored::ZOOM_KEY), Source::External, |_| accessibility().take_stored_zoom()).forever();
        storage::subscribe(Some(stored::MOTION_KEY), Source::External, |_| accessibility().take_stored_motion()).forever();
        storage::subscribe(Some(storage::SESSION_USER_ID_KEY), Source::Any, |_| accessibility().take_stored_neko()).forever();
        storage::subscribe(None, Source::External, |key| {
            if key.is_none_or(stored::is_neko_key) {
                accessibility().take_stored_neko();
            }
        })
        .forever();
        storage::subscribe(Some(stored::VIDEO_SEEK_KEY), Source::External, |_| {
            let value = stored::read_video_seek_preview_thumbnails();
            accessibility().settings.show_video_seek_preview_thumbnails.set(value);
        })
        .forever();
        rx::untracked(|| {
            if let Some(root) = dom::document().document_element() {
                let _ = root.class_list().toggle_with_force("reduced-motion", this.use_reduced_motion());
            }
            this.apply_zoom(this.zoom_level());
        });
        this
    }

    pub fn system_reduced_motion(&self) -> bool {
        self.system_reduced_motion.get()
    }

    /// `Accessibility.useReducedMotion`.
    pub fn use_reduced_motion(&self) -> bool {
        if self.sync_reduced_motion_with_system() {
            self.system_reduced_motion()
        } else {
            self.reduced_motion_override().unwrap_or(false)
        }
    }
    pub fn use_smooth_scrolling(&self) -> bool {
        !self.use_reduced_motion()
    }
    pub fn text_selection_enabled(&self) -> bool {
        self.enable_text_selection()
    }

    pub fn is_animation_kept_under_reduced_motion(&self, kind: AnimatedMediaKind) -> bool {
        match kind {
            AnimatedMediaKind::Emoji => self.keep_animated_emoji_under_reduced_motion(),
            AnimatedMediaKind::Gif => self.keep_gif_auto_play_under_reduced_motion(),
            AnimatedMediaKind::Sticker => self.keep_sticker_animation_under_reduced_motion(),
        }
    }

    pub fn message_group_spacing_value(&self, message_display_compact: bool) -> f64 {
        if message_display_compact { self.compact_message_group_spacing() } else { self.message_group_spacing() }
    }
    /// `Accessibility.subscribe`: runs now and when the space between messages changes.
    pub fn on_message_group_spacing(&self, run: impl Fn() + 'static) -> rx::Disposer {
        rx::autorun(move || {
            accessibility().message_group_spacing();
            accessibility().compact_message_group_spacing();
            rx::untracked(&run);
        })
    }

    /// Checks, sets and keeps what `patch` has.
    pub fn update_settings(&self, mut patch: AccessibilityPatch) {
        rx::untracked(|| {
            rx::batch(|| {
                let has_motion = patch.sync_reduced_motion_with_system.is_some()
                    || patch.reduced_motion_override.is_some()
                    || patch.enable_smooth_scrolling.is_some()
                    || patch.keep_animated_emoji_under_reduced_motion.is_some()
                    || patch.keep_gif_auto_play_under_reduced_motion.is_some()
                    || patch.keep_sticker_animation_under_reduced_motion.is_some();
                // `null` leaves the present choice, as in the source.
                patch.reduced_motion_override.take_if(|value| value.is_none());
                patch.saturation_factor = patch.saturation_factor.map(|factor| clamp(factor, 0.0, 1.0));
                patch.tts_rate = patch.tts_rate.map(|rate| clamp(rate, 0.1, 2.0));
                patch.font_size = patch.font_size.map(clamp_font_size);
                patch.message_gutter = patch.message_gutter.map(clamp_message_gutter);
                patch.message_group_spacing =
                    patch.message_group_spacing.map(|spacing| clamp_spacing(spacing, self.message_group_spacing()));
                patch.compact_message_group_spacing = patch
                    .compact_message_group_spacing
                    .map(|spacing| clamp_spacing(spacing, self.compact_message_group_spacing()));
                let css = patch.custom_theme_css.take().map(stored::normalize_custom_theme_css);
                let css_sync = patch.custom_theme_css_sync_across_devices.take();
                let zoom_level = patch.zoom_level.take().unwrap_or_else(|| self.zoom_level());
                let show_neko = patch.show_neko.filter(|value| *value != self.show_neko());
                let keep_neko_still = patch.keep_neko_still.filter(|value| *value != self.keep_neko_still());
                let video_seek = patch
                    .show_video_seek_preview_thumbnails
                    .filter(|value| *value != self.show_video_seek_preview_thumbnails());

                self.settings.assign(patch);
                if has_motion {
                    self.motion_settings().write();
                }
                if let Some(css) = css {
                    stored::write_custom_theme_css(css.as_deref());
                    self.settings.custom_theme_css.set(css);
                }
                if let Some(sync) = css_sync {
                    self.set_custom_theme_css_sync_across_devices(sync);
                }
                self.set_zoom_level(zoom_level);
                if let Some(value) = show_neko {
                    stored::write_show_neko(value);
                }
                if let Some(value) = keep_neko_still {
                    stored::write_keep_neko_still(value);
                }
                if let Some(value) = video_seek {
                    stored::write_video_seek_preview_thumbnails(value);
                }
            })
        })
    }

    pub fn set_custom_theme_css_sync_across_devices(&self, sync: bool) {
        if sync == self.settings.custom_theme_css_sync_across_devices.get_untracked() {
            return;
        }
        rx::batch(|| {
            let own = stored::normalize_custom_theme_css(self.settings.custom_theme_css.get_untracked());
            let server = stored::normalize_custom_theme_css(self.server_custom_theme_css.get_untracked());
            if sync && own.is_none() && server.is_some() {
                stored::write_custom_theme_css(server.as_deref());
                self.settings.custom_theme_css.set(server);
            }
            self.settings.custom_theme_css_sync_across_devices.set(sync);
            stored::write_custom_theme_css_sync(sync);
        });
    }
    pub fn load_custom_theme_css_from_storage(&self) {
        rx::batch(|| {
            self.settings.custom_theme_css.set(stored::read_custom_theme_css());
            self.settings.custom_theme_css_sync_across_devices.set(stored::read_custom_theme_css_sync());
        });
    }

    // ---- the account's copy, for crate `state` ----

    /// `toMessage`: what the account's copy holds. Follow it with `rx::reaction(|| accessibility().synced_snapshot(), ...)`.
    ///
    /// The fields that belong to this device only (zoom, motion, neko, video thumbnails) have their
    /// defaults here and are not sent; `custom_theme_css` is the account's while the device does not follow it.
    pub fn synced_snapshot(&self) -> AccessibilitySettings {
        let own = AccessibilitySettings::default();
        AccessibilitySettings {
            zoom_level: own.zoom_level,
            sync_reduced_motion_with_system: own.sync_reduced_motion_with_system,
            reduced_motion_override: own.reduced_motion_override,
            enable_smooth_scrolling: own.enable_smooth_scrolling,
            keep_animated_emoji_under_reduced_motion: own.keep_animated_emoji_under_reduced_motion,
            keep_gif_auto_play_under_reduced_motion: own.keep_gif_auto_play_under_reduced_motion,
            keep_sticker_animation_under_reduced_motion: own.keep_sticker_animation_under_reduced_motion,
            show_neko: own.show_neko,
            keep_neko_still: own.keep_neko_still,
            show_video_seek_preview_thumbnails: own.show_video_seek_preview_thumbnails,
            custom_theme_css: if self.custom_theme_css_sync_across_devices() {
                self.custom_theme_css()
            } else {
                self.server_custom_theme_css.get()
            },
            ..self.settings.snapshot()
        }
    }

    /// `applyMessage`: takes the account's copy over. A field the message does not have is `None`;
    /// fields that belong to this device are ignored.
    pub fn apply_synced(&self, mut message: AccessibilityPatch) {
        rx::untracked(|| {
            rx::batch(|| {
                let spacing = message.message_group_spacing.map(|s| clamp_spacing(s, self.message_group_spacing()));
                if let (Some(legacy), None) = (spacing, message.compact_message_group_spacing) {
                    let both = migrate_legacy_message_group_spacing(legacy, false);
                    message.message_group_spacing = Some(both.comfy);
                    message.compact_message_group_spacing = Some(both.compact);
                } else {
                    message.message_group_spacing = spacing;
                    message.compact_message_group_spacing = message
                        .compact_message_group_spacing
                        .map(|s| clamp_spacing(s, self.compact_message_group_spacing()));
                }
                message.message_gutter = message.message_gutter.map(clamp_message_gutter);
                message.font_size = message.font_size.map(clamp_font_size);
                match message.custom_theme_css.take() {
                    None => self.server_custom_theme_css.set(None),
                    Some(css) => {
                        let css = stored::normalize_custom_theme_css(css);
                        self.server_custom_theme_css.set(css.clone());
                        if self.custom_theme_css_sync_across_devices() {
                            stored::write_custom_theme_css(css.as_deref());
                            self.settings.custom_theme_css.set(css);
                        }
                    }
                }
                self.settings.assign(AccessibilityPatch {
                    zoom_level: None,
                    sync_reduced_motion_with_system: None,
                    reduced_motion_override: None,
                    enable_smooth_scrolling: None,
                    keep_animated_emoji_under_reduced_motion: None,
                    keep_gif_auto_play_under_reduced_motion: None,
                    keep_sticker_animation_under_reduced_motion: None,
                    show_neko: None,
                    keep_neko_still: None,
                    show_video_seek_preview_thumbnails: None,
                    custom_theme_css_sync_across_devices: None,
                    ..message
                });
            })
        })
    }

    // ---- zoom ----

    pub fn adjust_zoom(&self, larger: bool) {
        let zoom_level = stored::next_zoom_level(self.settings.zoom_level.get_untracked(), larger);
        self.update_settings(AccessibilityPatch { zoom_level: Some(zoom_level), ..Default::default() });
    }
    fn set_zoom_level(&self, level: f64) {
        let zoom_level = stored::clamp_zoom_level(level);
        self.settings.zoom_level.set(zoom_level);
        stored::write_zoom_level(zoom_level);
        self.apply_zoom(zoom_level);
    }
    pub fn apply_zoom(&self, level: f64) {
        apply_app_zoom(stored::clamp_zoom_level(level) * 100.0, None);
        stored::clear_zoom_preboot_mirror();
    }
    /// Once the account's settings are there.
    pub fn apply_stored_zoom(&self) {
        self.set_zoom_level(stored::read_zoom_level().unwrap_or_else(|| self.settings.zoom_level.get_untracked()));
    }

    // ---- what another window changed ----

    fn take_stored_zoom(&self) {
        if let Some(zoom_level) = stored::read_zoom_level() {
            if zoom_level != self.settings.zoom_level.get_untracked() {
                self.settings.zoom_level.set(zoom_level);
                self.apply_zoom(zoom_level);
            }
        }
    }
    fn motion_settings(&self) -> MotionSettings {
        MotionSettings {
            sync_with_system: self.sync_reduced_motion_with_system(),
            reduced: self.reduced_motion_override(),
            smooth_scrolling: self.enable_smooth_scrolling(),
            keep_emoji: self.keep_animated_emoji_under_reduced_motion(),
            keep_gif: self.keep_gif_auto_play_under_reduced_motion(),
            keep_sticker: self.keep_sticker_animation_under_reduced_motion(),
        }
    }
    fn take_stored_motion(&self) {
        let motion = MotionSettings::read().unwrap_or_default();
        self.settings.assign(AccessibilityPatch {
            sync_reduced_motion_with_system: Some(motion.sync_with_system),
            reduced_motion_override: Some(motion.reduced),
            enable_smooth_scrolling: Some(motion.smooth_scrolling),
            keep_animated_emoji_under_reduced_motion: Some(motion.keep_emoji),
            keep_gif_auto_play_under_reduced_motion: Some(motion.keep_gif),
            keep_sticker_animation_under_reduced_motion: Some(motion.keep_sticker),
            ..Default::default()
        });
    }
    fn take_stored_neko(&self) {
        self.settings.show_neko.set(stored::read_show_neko());
        self.settings.keep_neko_still.set(stored::read_keep_neko_still());
    }

    /// `Accessibility.useSmoothScrolling`.
    pub fn use_smooth_scrolling(&self) -> bool {
        !self.use_reduced_motion()
    }
}

/// Whether the system asks for less movement now; follows it from here on.
fn watch_system_motion() -> bool {
    let Ok(Some(query)) = dom::window().match_media("(prefers-reduced-motion: reduce)") else { return false };
    Listener::new(&query, "change", |event: web::MediaQueryListEvent| {
        accessibility().system_reduced_motion.set(event.matches());
    })
    .forever();
    query.matches()
}

/// `Math.max(low, Math.min(high, value))`
fn clamp(value: f64, low: f64, high: f64) -> f64 {
    value.min(high).max(low)
}
fn clamp_font_size(size: f64) -> f64 {
    if size.is_finite() { clamp(size, 8.0, 48.0) } else { DEFAULT_FONT_SIZE_PX }
}
fn clamp_spacing(spacing: f64, fallback: f64) -> f64 {
    if spacing.is_finite() { clamp(spacing, 0.0, 64.0) } else { fallback }
}
fn clamp_message_gutter(gutter: f64) -> f64 {
    if gutter.is_finite() { clamp(gutter, 0.0, 200.0) } else { DEFAULT_MESSAGE_GUTTER_PX }
}
