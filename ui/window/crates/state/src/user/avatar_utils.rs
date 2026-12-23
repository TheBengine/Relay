// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/AvatarUtils.ts

//! Addresses of the pictures of people, communities and their expressions. A `size` that is `None` is the usual one of
//! the source; it counts in the page's own pixels. Without a picture a community gives an empty text and a person a default one.

use crate::app::runtime_config_snapshot::RuntimeConfigSnapshot;
pub use crate::messaging::media_proxy_utils::snap_media_proxy_image_size;
use crate::messaging::media_proxy_utils::{
    build_media_proxy_url, media_url, set_path_query_params, MediaProxyOptions, LARGEST_MEDIA_PROXY_IMAGE_SIZE, MEDIA_PROXY_IMAGE_SIZE_LADDER,
};
use crate::runtime_config;
use base::constants::media_proxy_asset_sizes::{MEDIA_PROXY_AVATAR_SIZE_DEFAULT, MEDIA_PROXY_ICON_SIZE_DEFAULT};
use base::{Id, Str};
use css::files;
use rustc_hash::FxHashMap;
use std::cell::RefCell;

const DEFAULT_AVATAR_PRIMARY_COLORS: [u32; 6] = [0x4641d9, 0xf0b100, 0x00bba7, 0x2b7fff, 0xad46ff, 0x6a7282];
const DEFAULT_AVATARS: [&str; 6] = [
    files::IMAGES_AVATARS_0_PNG,
    files::IMAGES_AVATARS_1_PNG,
    files::IMAGES_AVATARS_2_PNG,
    files::IMAGES_AVATARS_3_PNG,
    files::IMAGES_AVATARS_4_PNG,
    files::IMAGES_AVATARS_5_PNG,
];
const NEUTRAL_DEFAULT_AVATARS: [&str; 6] = [
    files::IMAGES_AVATARS_NEUTRAL_0_PNG,
    files::IMAGES_AVATARS_NEUTRAL_1_PNG,
    files::IMAGES_AVATARS_NEUTRAL_2_PNG,
    files::IMAGES_AVATARS_NEUTRAL_3_PNG,
    files::IMAGES_AVATARS_NEUTRAL_4_PNG,
    files::IMAGES_AVATARS_NEUTRAL_5_PNG,
];

const GUILD_BANNER_CSS_WIDTH: f64 = 360.0;
const GUILD_RAIL_ICON_CSS_SIZE: f64 = 44.0;
const GUILD_EMBED_SPLASH_CSS_WIDTH: f64 = 360.0;
const GUILD_SPLASH_FALLBACK_CSS_WIDTH: f64 = 1024.0;
const BANNER_SIZE_DEFAULT: f64 = 1024.0;
const AVATAR_SIZE_DEFAULT: f64 = MEDIA_PROXY_AVATAR_SIZE_DEFAULT as f64;
const ICON_SIZE_DEFAULT: f64 = MEDIA_PROXY_ICON_SIZE_DEFAULT as f64;

/// The smallest and the largest size the server makes of each.
const WIDE_ASSET: (u32, u32) = (480, 2400);
const ICON: (u32, u32) = (128, 1024);
const ROLE_ICON: (u32, u32) = (16, 512);

/// `a_` before the name of a picture says that it moves.
pub fn parse_avatar_hash(value: &str) -> (bool, &str) {
    match value.strip_prefix("a_") {
        Some(hash) => (true, hash),
        None => (false, value),
    }
}

fn default_avatar_index(id: Id) -> usize {
    (id.0 % 6) as usize
}

pub fn get_default_avatar_primary_color(id: Id) -> u32 {
    DEFAULT_AVATAR_PRIMARY_COLORS.get(default_avatar_index(id)).copied().unwrap_or_default()
}

fn branding_replaces_default_avatars(snapshot: &RuntimeConfigSnapshot) -> bool {
    snapshot.app_public.branding.icon_url.is_some() || snapshot.app_public.branding.symbol_url.is_some()
}

fn pick_default_avatar(index: i64, neutral: bool) -> Str {
    let avatars = if neutral { NEUTRAL_DEFAULT_AVATARS } else { DEFAULT_AVATARS };
    Str::Static(avatars.get(index.rem_euclid(6) as usize).copied().unwrap_or_default())
}

pub fn get_default_avatar_url_for_index(index: i64) -> Str {
    let snapshot = runtime_config().get_snapshot_or_null();
    pick_default_avatar(index, snapshot.is_some_and(|of| of.features.self_hosted && branding_replaces_default_avatars(&of)))
}

pub fn get_default_avatar_url_for_instance(id: Id, instance: &RuntimeConfigSnapshot) -> Str {
    let neutral = instance.features.self_hosted && branding_replaces_default_avatars(instance);
    pick_default_avatar(default_avatar_index(id) as i64, neutral)
}

pub fn get_default_avatar_url(id: Id) -> Str {
    get_default_avatar_url_for_index(default_avatar_index(id) as i64)
}

fn snap_within(css_pixels: f64, (least, most): (u32, u32)) -> u32 {
    let ladder = MEDIA_PROXY_IMAGE_SIZE_LADDER;
    let floor = ladder.iter().find(|rung| **rung >= least).copied().unwrap_or(LARGEST_MEDIA_PROXY_IMAGE_SIZE);
    let ceiling = ladder.iter().rev().find(|rung| **rung <= most).copied().unwrap_or(floor);
    snap_media_proxy_image_size(css_pixels, false).max(floor).min(ceiling)
}

fn viewport_splash_size() -> u32 {
    let read = |of: &wasm_bindgen::JsValue, name: &str| js_sys::Reflect::get(of, &name.into()).unwrap_or_default();
    let width = read(&read(&view::dom::window(), "screen"), "width").as_f64().unwrap_or(f64::NAN);
    snap_within(if width.is_finite() && width > 0.0 { width } else { GUILD_SPLASH_FALLBACK_CSS_WIDTH }, WIDE_ASSET)
}

/// The picture of the account that speaks for the server.
pub fn get_system_user_branding_avatar_url(user_id: Id) -> Option<Str> {
    if user_id != Id(0) || !runtime_config().is_self_hosted() {
        return None;
    }
    let app_public = runtime_config().get_snapshot_or_null()?.app_public.clone();
    app_public.branding.icon_url.clone().or_else(|| app_public.branding.logo_url.clone())
}

pub fn get_system_user_branding_color(user_id: Id) -> Option<Str> {
    if user_id != Id(0) || !runtime_config().is_self_hosted() {
        return None;
    }
    runtime_config().get_snapshot_or_null()?.app_public.branding.theme_color.clone()
}

/// The name to ask for, and whether it shall move.
fn parse_media_hash_for_request(value: &str, animated: bool) -> (&str, bool) {
    let (is_animated, hash) = parse_avatar_hash(value);
    if is_animated && animated {
        (value, true)
    } else {
        (hash, false)
    }
}

fn media_url_of(endpoint: &str, path: &str, hash: &str, size: u32, format: &str, animated: bool) -> Str {
    if endpoint.is_empty() {
        return Str::EMPTY;
    }
    let endpoint = endpoint.strip_suffix('/').unwrap_or(endpoint);
    let url = format!("{endpoint}/{path}/{hash}.{format}?size={size}");
    build_media_proxy_url(&url, MediaProxyOptions { animated, ..Default::default() })
}

fn webp(path: String, picture: &str, size: u32, animated: bool) -> Str {
    let (hash, animated) = parse_media_hash_for_request(picture, animated);
    media_url_of(&runtime_config().media_endpoint(), &path, hash, size, "webp", animated)
}

fn there(picture: Option<&str>) -> Option<&str> {
    picture.filter(|picture| !picture.is_empty())
}

pub fn get_user_avatar_url(id: Id, avatar: Option<&str>, animated: bool, size: Option<f64>) -> Str {
    get_user_avatar_url_for_endpoint(id, avatar, &runtime_config().media_endpoint(), animated, size)
}

/// `getUserAvatarURLForInstance`; only Fluxer's desktop app needs the key of the instance.
pub fn get_user_avatar_url_for_endpoint(id: Id, avatar: Option<&str>, endpoint: &str, animated: bool, size: Option<f64>) -> Str {
    let Some(avatar) = there(avatar) else { return get_default_avatar_url(id) };
    let (hash, animated) = parse_media_hash_for_request(avatar, animated);
    let size = snap_within(size.unwrap_or(AVATAR_SIZE_DEFAULT), ICON);
    media_url_of(endpoint, &format!("avatars/{id}"), hash, size, "webp", animated)
}

pub fn get_user_notification_avatar_url(id: Id, avatar: Option<&str>, size: Option<f64>) -> Str {
    get_user_notification_avatar_url_for_endpoint(id, avatar, &runtime_config().media_endpoint(), size)
}

pub fn get_user_notification_avatar_url_for_endpoint(id: Id, avatar: Option<&str>, endpoint: &str, size: Option<f64>) -> Str {
    let Some(avatar) = there(avatar) else { return get_default_avatar_url(id) };
    let (hash, _) = parse_media_hash_for_request(avatar, false);
    let size = snap_within(size.unwrap_or(AVATAR_SIZE_DEFAULT), ICON);
    media_url_of(endpoint, &format!("avatars/{id}"), hash, size, "png", false)
}

pub fn get_guild_member_notification_avatar_url(
    guild_id: Id,
    user_id: Id,
    avatar: Option<&str>,
    member_avatar: Option<&str>,
    avatar_unset: bool,
    size: Option<f64>,
) -> Str {
    if avatar_unset {
        return get_user_notification_avatar_url(user_id, None, size);
    }
    let Some(member_avatar) = there(member_avatar) else { return get_user_notification_avatar_url(user_id, avatar, size) };
    let (hash, _) = parse_media_hash_for_request(member_avatar, false);
    let path = format!("guilds/{guild_id}/users/{user_id}/avatars");
    media_url_of(&runtime_config().media_endpoint(), &path, hash, snap_within(size.unwrap_or(AVATAR_SIZE_DEFAULT), ICON), "png", false)
}

pub fn get_user_banner_url(id: Id, banner: Option<&str>, animated: bool, size: Option<f64>) -> Str {
    let Some(banner) = there(banner) else { return Str::EMPTY };
    webp(format!("banners/{id}"), banner, snap_within(size.unwrap_or(BANNER_SIZE_DEFAULT), WIDE_ASSET), animated)
}

pub fn get_guild_icon_url(id: Id, icon: Option<&str>, animated: bool, size: Option<f64>) -> Str {
    let Some(icon) = there(icon) else { return Str::EMPTY };
    webp(format!("icons/{id}"), icon, snap_within(size.unwrap_or(ICON_SIZE_DEFAULT), ICON), animated)
}

pub fn get_guild_rail_icon_url(id: Id, icon: Option<&str>, animated: bool) -> Str {
    if there(icon).is_none() {
        return Str::EMPTY;
    }
    get_guild_icon_url(id, icon, animated, Some(GUILD_RAIL_ICON_CSS_SIZE * ui::utils::app_zoom::app_rem_scale()))
}

pub fn get_role_icon_url(id: Id, icon: Option<&str>, css_size: f64) -> Str {
    let Some(icon) = there(icon) else { return Str::EMPTY };
    if icon.starts_with("data:") {
        return icon.to_string().into();
    }
    let ratio = view::dom::window().device_pixel_ratio();
    let ratio = if ratio == 0.0 || ratio.is_nan() { 1.0 } else { ratio };
    let size = snap_within(css_size * ui::utils::app_zoom::app_rem_scale() * ratio.max(2.0), ROLE_ICON);
    media_url_of(&runtime_config().media_endpoint(), &format!("role-icons/{id}"), icon, size, "webp", false)
}

pub fn get_guild_splash_url(id: Id, splash: Option<&str>) -> Str {
    let Some(splash) = there(splash) else { return Str::EMPTY };
    media_url_of(&runtime_config().media_endpoint(), &format!("splashes/{id}"), splash, viewport_splash_size(), "webp", false)
}

pub fn get_guild_banner_url(id: Id, banner: Option<&str>, animated: bool) -> Str {
    let Some(banner) = there(banner) else { return Str::EMPTY };
    webp(format!("banners/{id}"), banner, snap_within(GUILD_BANNER_CSS_WIDTH, WIDE_ASSET), animated)
}

pub fn get_guild_member_avatar_url(
    guild_id: Id,
    user_id: Id,
    avatar: Option<&str>,
    member_avatar: Option<&str>,
    animated: bool,
    size: Option<f64>,
) -> Str {
    let Some(member_avatar) = there(member_avatar) else { return get_user_avatar_url(user_id, avatar, animated, size) };
    let size = snap_within(size.unwrap_or(AVATAR_SIZE_DEFAULT), ICON);
    webp(format!("guilds/{guild_id}/users/{user_id}/avatars"), member_avatar, size, animated)
}

/// `avatar_unset`: the person chose to have no picture in this community.
#[allow(clippy::too_many_arguments)]
pub fn get_guild_member_display_avatar_url(
    guild_id: Id,
    user_id: Id,
    avatar: Option<&str>,
    member_avatar: Option<&str>,
    avatar_unset: bool,
    animated: bool,
    size: Option<f64>,
) -> Str {
    if avatar_unset {
        return get_user_avatar_url(user_id, None, animated, size);
    }
    get_guild_member_avatar_url(guild_id, user_id, avatar, member_avatar, animated, size)
}

pub fn get_guild_member_banner_url(
    guild_id: Id,
    user_id: Id,
    banner: Option<&str>,
    member_banner: Option<&str>,
    animated: bool,
    size: Option<f64>,
) -> Str {
    let Some(member_banner) = there(member_banner) else { return get_user_banner_url(user_id, banner, animated, size) };
    let size = snap_within(size.unwrap_or(BANNER_SIZE_DEFAULT), WIDE_ASSET);
    webp(format!("guilds/{guild_id}/users/{user_id}/banners"), member_banner, size, animated)
}

pub fn get_guild_embed_splash_url(id: Id, embed_splash: Option<&str>) -> Str {
    let Some(splash) = there(embed_splash) else { return Str::EMPTY };
    let size = snap_within(GUILD_EMBED_SPLASH_CSS_WIDTH, WIDE_ASSET);
    media_url_of(&runtime_config().media_endpoint(), &format!("embed-splashes/{id}"), splash, size, "webp", false)
}

pub fn get_channel_icon_url(id: Id, icon: Option<&str>, size: Option<f64>, animated: bool) -> Str {
    get_guild_icon_url(id, icon, animated, size)
}

pub fn get_webhook_avatar_url(id: Id, avatar: Option<&str>, animated: bool) -> Str {
    get_user_avatar_url(id, avatar, animated, None)
}

const URL_CACHE_LIMIT: usize = 4096;
/// The endpoint, whether it moves, the size (0 for emoji) and the id.
type UrlCache = FxHashMap<(Str, bool, u32, Id), Str>;
thread_local! {
    static EMOJI_URL_CACHE: RefCell<UrlCache> = RefCell::default();
    static STICKER_URL_CACHE: RefCell<UrlCache> = RefCell::default();
}

fn cached(cache: &'static std::thread::LocalKey<RefCell<UrlCache>>, animated: bool, size: u32, id: Id, make: impl FnOnce() -> Str) -> Str {
    let key = (runtime_config().media_endpoint(), animated, size, id);
    if let Some(url) = cache.with_borrow(|cache| cache.get(&key).cloned()) {
        return url;
    }
    let url = make();
    cache.with_borrow_mut(|cache| {
        if cache.len() >= URL_CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(key, url.clone());
    });
    url
}

/// `is_animatable`: whether it can move at all; `None` when nobody knows.
pub fn get_emoji_url(id: Id, animated: bool, is_animatable: Option<bool>) -> Str {
    let animated = animated && is_animatable != Some(false);
    cached(&EMOJI_URL_CACHE, animated, 0, id, || {
        media_url(&format!("emojis/{id}.webp"), MediaProxyOptions { animated, ..Default::default() })
    })
}

/// `size` is 320 or 160; `None` is 320.
pub fn get_sticker_url(id: Id, animated: bool, is_animatable: Option<bool>, size: Option<u32>) -> Str {
    let animated = animated && is_animatable != Some(false);
    let size = if size.unwrap_or(320) == 320 { 320 } else { 160 };
    cached(&STICKER_URL_CACHE, animated, size, id, || {
        let path = set_path_query_params(&format!("stickers/{id}.webp"), &[("size", Some(size.to_string()))]);
        media_url(&path, MediaProxyOptions { animated, ..Default::default() })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::runtime_config_snapshot::{runtime_snapshot_from_discovery, RELAY_DOCUMENT};

    #[test]
    fn addresses_of_pictures() {
        runtime_config().apply_snapshot(runtime_snapshot_from_discovery(RELAY_DOCUMENT).unwrap()).unwrap();
        let (me, guild) = (Id(700), Id(9));
        let media = "http://relay-app.localhost/media";
        assert_eq!(get_user_avatar_url(me, Some("a_12"), true, Some(40.0)), format!("{media}/avatars/700/a_12.webp?size=128&animated=true"));
        assert_eq!(get_user_avatar_url(me, Some("a_12"), false, None), format!("{media}/avatars/700/12.webp?size=160"));
        assert_eq!(get_user_avatar_url(me, None, true, None), files::IMAGES_AVATARS_4_PNG);
        assert_eq!(get_user_avatar_url(me, Some("x"), false, Some(5000.0)), format!("{media}/avatars/700/x.webp?size=1024"));
        assert_eq!(
            get_guild_member_avatar_url(guild, me, Some("x"), Some("a_y"), true, None),
            format!("{media}/guilds/9/users/700/avatars/a_y.webp?size=160&animated=true")
        );
        assert_eq!(get_guild_member_display_avatar_url(guild, me, Some("x"), Some("y"), true, false, None), files::IMAGES_AVATARS_4_PNG);
        assert_eq!(get_user_banner_url(me, Some("b"), false, Some(3000.0)), format!("{media}/banners/700/b.webp?size=2048"));
        assert_eq!(get_guild_banner_url(guild, Some("b"), false), format!("{media}/banners/9/b.webp?size=480"));
        assert_eq!(get_guild_icon_url(guild, Some(""), false, None), "");
        assert_eq!(get_emoji_url(me, true, Some(false)), format!("{media}/emojis/700.webp"));
        assert_eq!(get_sticker_url(me, true, None, Some(10)), format!("{media}/stickers/700.webp?size=160&animated=true"));
        assert_eq!(get_default_avatar_url_for_index(-1), files::IMAGES_AVATARS_5_PNG);
        assert_eq!(get_default_avatar_primary_color(me), 0xad46ff);
    }
}
