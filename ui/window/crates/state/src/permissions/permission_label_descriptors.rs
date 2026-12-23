// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/utils/PermissionLabelDescriptors.ts

//! The texts themselves are in `base::permission_texts`.

use base::permission_texts as texts;
use base::{tr, Permissions, Str};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionCategory {
    CommunityWide,
    MessagesMedia,
    Moderation,
    ChannelAccess,
    AudioVideo,
    Stage,
    ChannelManagement,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PermissionScope {
    #[default]
    Guild,
    Channel,
}

pub fn get_permission_title_descriptor(permission: Permissions, scope: PermissionScope) -> Option<Str> {
    if permission == Permissions::MENTION_EVERYONE {
        return Some(tr!("Use @everyone/@here and @roles"));
    }
    let own = if scope == PermissionScope::Channel { texts::channel_title(permission) } else { None };
    own.or_else(|| texts::title(permission)).map(Str::Static)
}

pub fn get_permission_description_descriptor(permission: Permissions, scope: PermissionScope) -> Option<Str> {
    let own = if scope == PermissionScope::Channel { texts::channel_description(permission) } else { None };
    own.or_else(|| texts::description(permission)).map(Str::Static)
}

pub fn format_permission_category_label(category: PermissionCategory) -> Str {
    match category {
        PermissionCategory::CommunityWide => tr!("Community-wide"),
        PermissionCategory::MessagesMedia => tr!("Messages & media"),
        PermissionCategory::Moderation => tr!("Moderation"),
        PermissionCategory::ChannelAccess => tr!("Channel access"),
        PermissionCategory::AudioVideo => tr!("Audio & video"),
        PermissionCategory::Stage => tr!("Stage"),
        PermissionCategory::ChannelManagement => tr!("Channel management"),
    }
}
