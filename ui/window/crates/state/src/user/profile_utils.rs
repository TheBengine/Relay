// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/ProfileUtils.ts

use crate::runtime_config;
use crate::user::profile::Profile;
use crate::user::user::User;
use base::constants::user_constants::profile_field_privacy_flags;
use base::wire::{Field, ProfileBadgeResponse, ProfileWire, UserProfile};
use base::Str;

/// What the profile settings show before it is saved. `Field::Absent` takes the person's own value.
#[derive(Clone, Debug, Default)]
pub struct MockProfile {
    pub preview_banner_url: Option<Str>,
    pub has_cleared_banner: bool,
    pub preview_bio: Field<Str>,
    pub preview_pronouns: Field<Str>,
    pub preview_accent_color: Field<u32>,
    pub preview_timezone_offset: Field<i32>,
    pub profile_badges: Vec<ProfileBadgeResponse>,
}

fn filled(text: Option<Str>) -> Option<Str> {
    text.filter(|text| !text.is_empty())
}

pub fn create_mock_profile(user: &User, options: MockProfile) -> Profile {
    let banner = match filled(options.preview_banner_url) {
        _ if options.has_cleared_banner => None,
        Some(url) => Some(url),
        None => filled(user.banner.cloned()),
    };
    let timezone_offset = match options.preview_timezone_offset {
        Field::Absent if user.timezone_privacy_flags.or(profile_field_privacy_flags::EVERYONE) != 0 => {
            user.timezone.value().and_then(|zone| base::time::time_zone_offset(zone))
        }
        preview => preview.cloned(),
    };
    Profile::new(
        &ProfileWire {
            user: Field::Is(user.to_wire()),
            user_profile: Field::Is(UserProfile {
                bio: options.preview_bio.over(filled(user.bio.cloned())),
                banner,
                pronouns: options.preview_pronouns.over(filled(user.pronouns.cloned())),
                accent_color: options.preview_accent_color.over(user.accent_color.cloned()),
                banner_color: None,
            }),
            timezone_offset: timezone_offset.map_or(Field::Null, Field::Is),
            profile_badges: Field::Is(options.profile_badges),
            ..Default::default()
        },
        None,
    )
}

pub fn custom_badge_image_url(asset_url: &str) -> Str {
    format!("{asset_url}?size=96").into()
}

pub fn profile_badge_image_url(badge: &ProfileBadgeResponse) -> Option<Str> {
    if let Some(asset) = &badge.asset {
        return Some(format!("{}/badges/{asset}.webp", runtime_config().static_cdn_endpoint()).into());
    }
    filled(badge.asset_url.clone()).map(|url| custom_badge_image_url(&url))
}

/// Loads the pictures, so that they stand there at once when they are shown.
pub fn warm_profile_badge_images(badges: &[ProfileBadgeResponse]) {
    for url in badges.iter().filter_map(profile_badge_image_url) {
        if let Ok(image) = web_sys::HtmlImageElement::new() {
            image.set_src(&url);
        }
    }
}
