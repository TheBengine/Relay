// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/ProfileDisplayUtils.ts

use crate::member::guild_member::GuildMember;
use crate::user::avatar_utils;
use crate::user::profile::Profile;
use crate::user::user::User;
use base::constants::media_proxy_asset_sizes::{MEDIA_PROXY_AVATAR_SIZE_DEFAULT, MEDIA_PROXY_PROFILE_BANNER_SIZE_MODAL};
use base::wire::UserProfile;
use base::{Id, Str};
use std::rc::Rc;

/// Whose profile is shown, and as what.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileDisplayContext {
    pub user: Rc<User>,
    pub profile: Option<Rc<Profile>>,
    pub guild_id: Option<Id>,
    pub guild_member: Option<Rc<GuildMember>>,
    pub guild_member_profile: Option<UserProfile>,
}

/// What is chosen in the settings and not saved yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfilePreviewOverrides {
    pub preview_avatar_url: Option<Str>,
    pub preview_banner_url: Option<Str>,
    pub preview_accent_color: Option<u32>,
    pub has_cleared_avatar: bool,
    pub has_cleared_banner: bool,
    pub ignore_guild_avatar: bool,
    pub ignore_guild_banner: bool,
}

impl ProfileDisplayContext {
    fn in_guild(&self, ignore: bool) -> Option<(Id, &GuildMember)> {
        self.guild_id.filter(|_| !ignore).zip(self.guild_member.as_deref())
    }
}

fn filled(text: Option<&Str>) -> Option<&Str> {
    text.filter(|text| !text.is_empty())
}

fn is_local(url: &str) -> bool {
    url.starts_with("blob:") || url.starts_with("data:")
}

fn get_profile_avatar_url(context: &ProfileDisplayContext, overrides: &ProfilePreviewOverrides, animated: bool, size: u32) -> Option<Str> {
    if overrides.has_cleared_avatar {
        return None;
    }
    if let Some(url) = filled(overrides.preview_avatar_url.as_ref()) {
        return Some(url.clone());
    }
    let user = &context.user;
    if let Some(url) = avatar_utils::get_system_user_branding_avatar_url(user.id) {
        return Some(url);
    }
    let (avatar, size) = (user.avatar.as_deref(), Some(f64::from(size)));
    Some(match context.in_guild(overrides.ignore_guild_avatar) {
        Some((guild_id, member)) => avatar_utils::get_guild_member_display_avatar_url(
            guild_id,
            user.id,
            avatar,
            member.avatar.as_deref(),
            member.is_avatar_unset(),
            animated,
            size,
        ),
        None => avatar_utils::get_user_avatar_url(user.id, avatar, animated, size),
    })
}

/// The picture for "view avatar"; `None` when there is only the default one.
pub fn get_profile_avatar_menu_url(context: &ProfileDisplayContext, overrides: &ProfilePreviewOverrides) -> Option<Str> {
    if overrides.has_cleared_avatar {
        return None;
    }
    if let Some(url) = filled(overrides.preview_avatar_url.as_ref()) {
        return Some(url.clone());
    }
    let (user, size) = (&context.user, Some(f64::from(MEDIA_PROXY_AVATAR_SIZE_DEFAULT)));
    let avatar = filled(user.avatar.as_ref()).map(Str::as_str);
    if let Some((guild_id, member)) = context.in_guild(overrides.ignore_guild_avatar) {
        if member.is_avatar_unset() {
            return None;
        }
        if let Some(own) = filled(member.avatar.as_ref()) {
            return Some(avatar_utils::get_guild_member_avatar_url(guild_id, user.id, avatar, Some(own), true, size));
        }
    }
    avatar.map(|avatar| avatar_utils::get_user_avatar_url(user.id, Some(avatar), true, size))
}

/// `size`: `None` is that of the profile window.
pub fn get_profile_banner_url(
    context: &ProfileDisplayContext,
    overrides: &ProfilePreviewOverrides,
    animated: bool,
    size: Option<u32>,
) -> Option<Str> {
    if overrides.has_cleared_banner {
        return None;
    }
    if let Some(url) = filled(overrides.preview_banner_url.as_ref()) {
        return Some(url.clone());
    }
    let user = &context.user;
    let size = Some(f64::from(size.unwrap_or(MEDIA_PROXY_PROFILE_BANNER_SIZE_MODAL)));
    if let Some((guild_id, member)) = context.in_guild(overrides.ignore_guild_banner) {
        if member.is_banner_unset() {
            return None;
        }
        if let Some(banner) = filled(context.guild_member_profile.as_ref().and_then(|profile| profile.banner.as_ref())) {
            return Some(if is_local(banner) {
                banner.clone()
            } else {
                avatar_utils::get_guild_member_banner_url(guild_id, user.id, Some(banner), Some(banner), animated, size)
            });
        }
    }
    let of_profile = context.profile.as_ref().and_then(|profile| profile.user_profile.banner.as_ref());
    let banner = filled(of_profile).or_else(|| filled(user.banner.value()))?;
    Some(if is_local(banner) { banner.clone() } else { avatar_utils::get_user_banner_url(user.id, Some(banner), animated, size) })
}

/// At rest, and under the pointer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfileBannerUrls {
    pub banner_url: Option<Str>,
    pub hover_banner_url: Option<Str>,
}

/// At rest, and under the pointer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfileAvatarUrls {
    pub avatar_url: Option<Str>,
    pub hover_avatar_url: Option<Str>,
}

pub fn get_profile_banner_urls(context: &ProfileDisplayContext, overrides: &ProfilePreviewOverrides, size: Option<u32>) -> ProfileBannerUrls {
    ProfileBannerUrls {
        banner_url: get_profile_banner_url(context, overrides, false, size),
        hover_banner_url: get_profile_banner_url(context, overrides, true, size),
    }
}

pub fn get_profile_avatar_urls(context: &ProfileDisplayContext, overrides: &ProfilePreviewOverrides, size: Option<u32>) -> ProfileAvatarUrls {
    let size = size.unwrap_or(MEDIA_PROXY_AVATAR_SIZE_DEFAULT);
    ProfileAvatarUrls {
        avatar_url: get_profile_avatar_url(context, overrides, false, size),
        hover_avatar_url: get_profile_avatar_url(context, overrides, true, size),
    }
}
