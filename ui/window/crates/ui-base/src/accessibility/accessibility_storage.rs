// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/state/Accessibility.ts: what is kept on this device, under the same keys

use host::synced::synced_preferences_codec::decode_synced_preferences_lenient;
use super::accessibility_settings::AccessibilitySettings;
use crate::utils::{js, json};
use host::storage::{app, keys, raw};
use view::js_sys::{Object, Reflect};
use view::prelude::*;

pub const ZOOM_LEVEL_MIN: f64 = 0.5;
pub const ZOOM_LEVEL_MAX: f64 = 2.0;
pub const ZOOM_LEVEL_MARKERS: [f64; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
const ZOOM_KEYBOARD_STEP_PCT: f64 = 10.0;

pub const ZOOM_KEY: &str = "Accessibility:zoomLevel";
pub const CUSTOM_THEME_KEY: &str = "Accessibility:customThemeCss";
pub const CUSTOM_THEME_SYNC_KEY: &str = "Accessibility:customThemeCssSyncAcrossDevices";
pub const MOTION_KEY: &str = "Accessibility:motion";
pub const SHOW_NEKO_KEY: &str = "Accessibility:showNeko";
pub const KEEP_NEKO_STILL_KEY: &str = "Accessibility:keepNekoStill";
pub const VIDEO_SEEK_KEY: &str = "Accessibility:videoSeekPreviewThumbnails";

pub fn clamp_zoom_level(level: f64) -> f64 {
    if !level.is_finite() {
        return 1.0;
    }
    js::round(level * 100.0).clamp(ZOOM_LEVEL_MIN * 100.0, ZOOM_LEVEL_MAX * 100.0) / 100.0
}

/// The next step of 10 % in this direction.
pub fn next_zoom_level(current: f64, larger: bool) -> f64 {
    let step = ZOOM_KEYBOARD_STEP_PCT;
    let current = js::round(clamp_zoom_level(current) * 100.0);
    let target =
        if larger { ((current + 1.0) / step).ceil() * step } else { ((current - 1.0) / step).floor() * step };
    target.clamp(ZOOM_LEVEL_MIN * 100.0, ZOOM_LEVEL_MAX * 100.0) / 100.0
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MotionSettings {
    pub sync_with_system: bool,
    pub reduced: Option<bool>,
    pub smooth_scrolling: bool,
    pub keep_emoji: bool,
    pub keep_gif: bool,
    pub keep_sticker: bool,
}

impl Default for MotionSettings {
    fn default() -> Self {
        Self {
            sync_with_system: true,
            reduced: None,
            smooth_scrolling: true,
            keep_emoji: false,
            keep_gif: false,
            keep_sticker: false,
        }
    }
}

impl MotionSettings {
    pub fn read() -> Option<Self> {
        let value = json::parse(&app().get(MOTION_KEY)?)?;
        let flag = |name| json::bool_field(&value, name);
        let override_ = json::field(&value, "reducedMotionOverride")
            .filter(|value| value.is_null() || value.as_bool().is_some())
            .map(|value| value.as_bool());
        let sync = flag("syncReducedMotionWithSystem");
        let smooth = flag("enableSmoothScrolling");
        let emoji = flag("keepAnimatedEmojiUnderReducedMotion");
        let gif = flag("keepGifAutoPlayUnderReducedMotion");
        let sticker = flag("keepStickerAnimationUnderReducedMotion");
        if override_.is_none() && [sync, smooth, emoji, gif, sticker].iter().all(Option::is_none) {
            return None;
        }
        Some(Self {
            sync_with_system: sync.unwrap_or(true),
            reduced: override_.flatten(),
            smooth_scrolling: smooth.unwrap_or(true),
            keep_emoji: emoji.unwrap_or(false),
            keep_gif: gif.unwrap_or(false),
            keep_sticker: sticker.unwrap_or(false),
        })
    }

    pub fn write(&self) {
        let value = Object::new();
        let put = |name: &str, field: JsValue| {
            let _ = Reflect::set(&value, &name.into(), &field);
        };
        put("syncReducedMotionWithSystem", self.sync_with_system.into());
        put("reducedMotionOverride", self.reduced.map_or(JsValue::NULL, JsValue::from));
        put("enableSmoothScrolling", self.smooth_scrolling.into());
        put("keepAnimatedEmojiUnderReducedMotion", self.keep_emoji.into());
        put("keepGifAutoPlayUnderReducedMotion", self.keep_gif.into());
        put("keepStickerAnimationUnderReducedMotion", self.keep_sticker.into());
        app().set(MOTION_KEY, json::stringify(&value));
    }
}

pub fn read_zoom_level() -> Option<f64> {
    json::parse(&app().get(ZOOM_KEY)?)?.as_f64().map(clamp_zoom_level)
}
pub fn write_zoom_level(level: f64) {
    app().set(ZOOM_KEY, clamp_zoom_level(level).to_string());
}
/// Only the desktop program of the source starts with a zoom; there is none to remember here.
pub fn clear_zoom_preboot_mirror() {
    raw::set(keys::ZOOM_PREBOOT_MIRROR, None);
}

fn read_bool(key: &str) -> Option<bool> {
    json::parse(&app().get(key)?)?.as_bool()
}

/// What the whole store was once kept as.
fn legacy_store() -> Option<JsValue> {
    let value = json::parse(&app().get(keys::ACCESSIBILITY)?).filter(json::is_record)?;
    let metadata = json::field(&value, "__mps__").filter(json::is_record);
    match metadata {
        Some(metadata) if json::number_field(&metadata, "version") != Some(1.0) => None,
        _ => Some(value),
    }
}

/// Motion once followed the account; what this computer kept of that.
fn followed_motion() -> Option<(Option<bool>, Option<bool>)> {
    let kept = decode_synced_preferences_lenient(Some(&app().get("UserSettings:syncedPreferencesLocal")?)).accessibility?;
    let motion = (kept.sync_reduced_motion_with_system, kept.reduced_motion_override);
    (motion != (None, None)).then_some(motion)
}

/// Zoom and motion as they were left; `None` when nothing is kept.
pub fn read_startup_settings() -> Option<(f64, MotionSettings)> {
    let zoom = read_zoom_level();
    let motion = MotionSettings::read();
    let legacy = legacy_store();
    let followed = if motion.is_none() { followed_motion() } else { None };
    if zoom.is_none() && motion.is_none() && legacy.is_none() && followed.is_none() {
        return None;
    }
    let motion = motion.unwrap_or_else(|| {
        let flag = |name| legacy.as_ref().and_then(|legacy| json::bool_field(legacy, name));
        let (sync_with_system, reduced) = followed.unwrap_or_default();
        MotionSettings {
            sync_with_system: flag("syncReducedMotionWithSystem").or(sync_with_system).unwrap_or(true),
            reduced: flag("reducedMotionOverride").or(reduced),
            ..Default::default()
        }
    });
    Some((zoom.unwrap_or(1.0), motion))
}

/// `readStoredSessionUserId`: whose account is signed in.
fn session_user_id() -> Option<Str> {
    app().get(keys::AUTH_SESSION_USER_ID).filter(|id| !matches!(id.as_str(), "" | "undefined" | "null"))
}

/// A flag of each account; before, there was one for all accounts, which the first to ask inherits.
fn read_account_flag(key: &str) -> bool {
    let user_key = session_user_id().map(|id| format!("{key}:{id}"));
    let value = user_key.as_deref().and_then(read_bool).or_else(|| read_bool(key)).unwrap_or(false);
    if let Some(user_key) = user_key {
        if app().get(key).is_some() {
            if app().get(&user_key).is_none() {
                app().set(&user_key, value.to_string());
            }
            app().remove(key);
        }
    }
    value
}
fn write_account_flag(key: &str, value: bool) {
    match session_user_id() {
        Some(id) => {
            app().set(&format!("{key}:{id}"), value.to_string());
            app().remove(key);
        }
        None => app().set(key, value.to_string()),
    }
}

pub fn read_show_neko() -> bool {
    read_account_flag(SHOW_NEKO_KEY)
}
pub fn write_show_neko(value: bool) {
    write_account_flag(SHOW_NEKO_KEY, value);
}
pub fn read_keep_neko_still() -> bool {
    read_account_flag(KEEP_NEKO_STILL_KEY)
}
pub fn write_keep_neko_still(value: bool) {
    write_account_flag(KEEP_NEKO_STILL_KEY, value);
}
/// Whether a change of this key may change one of the two flags above.
pub fn is_neko_key(key: &str) -> bool {
    [SHOW_NEKO_KEY, KEEP_NEKO_STILL_KEY].iter().any(|known| {
        key.strip_prefix(known).is_some_and(|rest| {
            rest.is_empty() || (rest.starts_with(':') && session_user_id().as_deref() == rest.get(1..))
        })
    })
}

pub fn read_video_seek_preview_thumbnails() -> bool {
    read_bool(VIDEO_SEEK_KEY).unwrap_or(false)
}
pub fn write_video_seek_preview_thumbnails(value: bool) {
    app().set(VIDEO_SEEK_KEY, value.to_string());
}

pub fn read_custom_theme_css() -> Option<Str> {
    let text = match app().get(CUSTOM_THEME_KEY) {
        Some(raw) => json::parse(&raw)?.as_string(),
        None => json::text_field(&legacy_store()?, "customThemeCss"),
    };
    text.map(Str::from)
}
pub fn write_custom_theme_css(css: Option<&str>) {
    app().set(CUSTOM_THEME_KEY, css.map_or_else(|| "null".into(), json::quoted));
}
pub fn read_custom_theme_css_sync() -> bool {
    read_bool(CUSTOM_THEME_SYNC_KEY).unwrap_or(false)
}
pub fn write_custom_theme_css_sync(value: bool) {
    app().set(CUSTOM_THEME_SYNC_KEY, value.to_string());
}

/// Nothing but spaces is no CSS.
pub fn normalize_custom_theme_css(css: Option<Str>) -> Option<Str> {
    css.filter(|css| !css.trim().is_empty())
}

/// The settings as this device kept them.
pub fn read_settings() -> AccessibilitySettings {
    let mut settings = AccessibilitySettings::default();
    if let Some((zoom_level, motion)) = read_startup_settings() {
        settings.zoom_level = zoom_level;
        settings.sync_reduced_motion_with_system = motion.sync_with_system;
        settings.reduced_motion_override = motion.reduced;
        settings.enable_smooth_scrolling = motion.smooth_scrolling;
        settings.keep_animated_emoji_under_reduced_motion = motion.keep_emoji;
        settings.keep_gif_auto_play_under_reduced_motion = motion.keep_gif;
        settings.keep_sticker_animation_under_reduced_motion = motion.keep_sticker;
        write_zoom_level(zoom_level);
        motion.write();
    }
    settings.show_neko = read_show_neko();
    settings.keep_neko_still = read_keep_neko_still();
    settings.show_video_seek_preview_thumbnails = read_video_seek_preview_thumbnails();
    settings.custom_theme_css = read_custom_theme_css();
    settings.custom_theme_css_sync_across_devices = read_custom_theme_css_sync();
    settings
}
