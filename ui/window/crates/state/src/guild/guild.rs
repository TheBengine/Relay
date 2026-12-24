// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/models/Guild.ts

use crate::app::limit_resolver_adapter::{resolve_guild_limit, LimitContext};
use crate::guild::guild_role::GuildRole;
use base::constants::guild_constants::{guild_features, guild_nsfw_level, guild_splash_card_alignment};
use base::constants::limit_constants::{EMOJI_MAX_SIZE, MAX_GUILD_EMOJIS, MAX_GUILD_STICKERS, STICKER_MAX_SIZE};
use base::constants::notification_constants::message_notifications;
use base::constants::{gateway_constants, stage_constants::stage_limits};
use base::perm::RelayFeatures;
use base::wire::{self, Field, When};
use base::{Id, Str};
use indexmap::IndexMap;
use rustc_hash::FxBuildHasher;
use std::rc::Rc;

/// The roles of a community by id, in the order the server gave them.
pub type Roles = IndexMap<Id, Rc<GuildRole>, FxBuildHasher>;

#[derive(Clone, Debug, PartialEq)]
pub struct SelfAssignableRole {
    pub id: Id,
    pub description: Str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SelfAssignableRoleSection {
    pub id: Str,
    pub content: Str,
    pub roles: Vec<SelfAssignableRole>,
    pub max_roles: Option<u32>,
    pub required_role_ids: Vec<Id>,
}

/// A community.
#[derive(Clone, Debug, PartialEq)]
pub struct Guild {
    pub id: Id,
    pub name: Str,
    pub icon: Option<Str>,
    pub banner: Option<Str>,
    pub banner_width: Option<u32>,
    pub banner_height: Option<u32>,
    pub splash: Option<Str>,
    pub splash_width: Option<u32>,
    pub splash_height: Option<u32>,
    pub splash_card_alignment: u32,
    pub embed_splash: Option<Str>,
    pub embed_splash_width: Option<u32>,
    pub embed_splash_height: Option<u32>,
    pub features: Rc<[Str]>,
    pub badge_ids: Rc<[Str]>,
    pub vanity_url_code: Option<Str>,
    pub owner_id: Id,
    pub system_channel_id: Option<Id>,
    pub system_channel_flags: u32,
    pub rules_channel_id: Option<Id>,
    pub afk_channel_id: Option<Id>,
    pub afk_timeout: u32,
    pub max_stage_video_channel_users: u32,
    pub roles: Rc<Roles>,
    pub verification_level: u32,
    pub mfa_level: u32,
    pub nsfw: bool,
    pub content_warning_level: u32,
    pub content_warning_text: Option<Str>,
    pub explicit_content_filter: u32,
    pub default_message_notifications: i64,
    pub disabled_operations: u32,
    /// Milliseconds since 1970, as every moment in the records.
    pub joined_at: Option<f64>,
    pub unavailable: bool,
    /// Looked at without having joined.
    pub visiting: bool,
    pub message_history_cutoff: Option<f64>,
    pub member_count: u32,
    pub self_assignable_role_sections: Rc<[SelfAssignableRoleSection]>,
    /// Relay's own: the text and colour of the community's page.
    pub relay_description: Option<Str>,
    pub relay_accent: Option<serde_json::Value>,
}

fn list(field: &Field<Vec<Str>>) -> Rc<[Str]> {
    field.value().map(|list| Rc::from(&list[..])).unwrap_or_default()
}
fn sections(field: &Field<Vec<wire::SelfAssignableRoleSection>>) -> Rc<[SelfAssignableRoleSection]> {
    let role = |role: &wire::SelfAssignableRole| SelfAssignableRole { id: role.id, description: role.description.or(Str::EMPTY) };
    let section = |section: &wire::SelfAssignableRoleSection| SelfAssignableRoleSection {
        id: section.id.clone(),
        content: section.content.clone(),
        roles: section.roles.iter().map(role).collect(),
        max_roles: section.max_roles.cloned(),
        required_role_ids: section.required_role_ids.cloned().unwrap_or_default(),
    };
    field.value().map(|sections| sections.iter().map(section).collect()).unwrap_or_default()
}

impl Guild {
    /// Everything the server does not name gets its default.
    pub fn new(guild: &wire::Guild) -> Self {
        let name = guild.name.or(Str::EMPTY);
        crate::theme::script_font_loader::note_text(&name);
        Self {
            id: guild.id,
            name,
            icon: guild.icon.cloned(),
            banner: guild.banner.cloned(),
            banner_width: guild.banner_width.cloned(),
            banner_height: guild.banner_height.cloned(),
            splash: guild.splash.cloned(),
            splash_width: guild.splash_width.cloned(),
            splash_height: guild.splash_height.cloned(),
            splash_card_alignment: guild.splash_card_alignment.or(guild_splash_card_alignment::CENTER),
            embed_splash: guild.embed_splash.cloned(),
            embed_splash_width: guild.embed_splash_width.cloned(),
            embed_splash_height: guild.embed_splash_height.cloned(),
            features: list(&guild.features),
            badge_ids: list(&guild.badge_ids),
            vanity_url_code: guild.vanity_url_code.cloned(),
            owner_id: guild.owner_id.or(Id::default()),
            system_channel_id: guild.system_channel_id.cloned(),
            system_channel_flags: guild.system_channel_flags.or(0),
            rules_channel_id: guild.rules_channel_id.cloned(),
            afk_channel_id: guild.afk_channel_id.cloned(),
            afk_timeout: guild.afk_timeout.or(0),
            max_stage_video_channel_users: guild.max_stage_video_channel_users.or(stage_limits::DEFAULT_MAX_VIDEO_USERS),
            roles: Rc::new(Self::roles_of(guild.id, guild.roles.value().map_or(&[], |roles| roles))),
            verification_level: guild.verification_level.or(0),
            mfa_level: guild.mfa_level.or(0),
            nsfw: guild.nsfw.or(false),
            content_warning_level: guild.content_warning_level.or(0),
            content_warning_text: guild.content_warning_text.cloned(),
            explicit_content_filter: guild.explicit_content_filter.or(0),
            default_message_notifications: guild.default_message_notifications.or(0),
            disabled_operations: guild.disabled_operations.or(0),
            joined_at: guild.joined_at.value().map(|at| at.ms()),
            unavailable: guild.unavailable.or(false),
            visiting: guild.visiting.or(false),
            message_history_cutoff: guild.message_history_cutoff.value().map(|at| at.ms()),
            member_count: guild.member_count.or(0),
            self_assignable_role_sections: sections(&guild.self_assignable_role_sections),
            relay_description: guild.relay_description.cloned(),
            relay_accent: guild.relay_accent.cloned(),
        }
    }

    pub fn roles_of(guild: Id, roles: &[wire::Role]) -> Roles {
        roles.iter().map(|role| (role.id, Rc::new(GuildRole::new(guild, role)))).collect()
    }

    /// `fromGuildReadyData`
    pub fn from_ready(guild: &wire::GuildReady) -> Self {
        let properties = &guild.properties;
        Self {
            roles: Rc::new(Self::roles_of(properties.id, guild.roles.value().map_or(&[], |roles| roles))),
            joined_at: guild.joined_at.value().map(|at| at.ms()),
            unavailable: guild.unavailable.or(false),
            visiting: guild.visiting.or(false),
            ..Self::new(properties)
        }
    }

    pub fn with_roles(&self, roles: Roles) -> Self {
        Self { roles: Rc::new(roles), ..self.clone() }
    }

    pub fn to_wire(&self) -> wire::Guild {
        let section = |section: &SelfAssignableRoleSection| wire::SelfAssignableRoleSection {
            id: section.id.clone(),
            content: section.content.clone(),
            roles: section
                .roles
                .iter()
                .map(|role| wire::SelfAssignableRole { id: role.id, description: Field::Is(role.description.clone()) })
                .collect(),
            max_roles: section.max_roles.into(),
            required_role_ids: Field::Is(section.required_role_ids.clone()),
        };
        let when = |at: Option<f64>| at.map_or(Field::Absent, |at| Field::Is(When::from_ms(at)));
        wire::Guild {
            id: self.id,
            name: Field::Is(self.name.clone()),
            icon: self.icon.clone().into(),
            banner: self.banner.clone().into(),
            banner_width: self.banner_width.into(),
            banner_height: self.banner_height.into(),
            splash: self.splash.clone().into(),
            splash_width: self.splash_width.into(),
            splash_height: self.splash_height.into(),
            splash_card_alignment: Field::Is(self.splash_card_alignment),
            embed_splash: self.embed_splash.clone().into(),
            embed_splash_width: self.embed_splash_width.into(),
            embed_splash_height: self.embed_splash_height.into(),
            vanity_url_code: self.vanity_url_code.clone().into(),
            owner_id: Field::Is(self.owner_id),
            system_channel_id: self.system_channel_id.into(),
            system_channel_flags: Field::Is(self.system_channel_flags),
            rules_channel_id: self.rules_channel_id.into(),
            afk_channel_id: self.afk_channel_id.into(),
            afk_timeout: Field::Is(self.afk_timeout),
            max_stage_video_channel_users: Field::Is(self.max_stage_video_channel_users),
            features: Field::Is(self.features.to_vec()),
            badge_ids: Field::Is(self.badge_ids.to_vec()),
            verification_level: Field::Is(self.verification_level),
            mfa_level: Field::Is(self.mfa_level),
            nsfw_level: Field::Is(self.nsfw_level()),
            nsfw: Field::Is(self.nsfw),
            content_warning_level: Field::Is(self.content_warning_level),
            content_warning_text: self.content_warning_text.clone().into(),
            explicit_content_filter: Field::Is(self.explicit_content_filter),
            default_message_notifications: Field::Is(self.default_message_notifications),
            disabled_operations: Field::Is(self.disabled_operations),
            message_history_cutoff: self.message_history_cutoff.map(When::from_ms).into(),
            self_assignable_role_sections: Field::Is(self.self_assignable_role_sections.iter().map(section).collect()),
            joined_at: when(self.joined_at),
            unavailable: Field::Is(self.unavailable),
            visiting: if self.visiting { Field::Is(true) } else { Field::Absent },
            member_count: Field::Is(self.member_count),
            roles: Field::Is(self.roles.values().map(|role| role.to_wire()).collect()),
            relay_description: self.relay_description.clone().into(),
            relay_accent: self.relay_accent.clone().into(),
            ..Default::default()
        }
    }

    pub fn role(&self, id: Id) -> Option<Rc<GuildRole>> {
        self.roles.get(&id).cloned()
    }

    pub fn has_feature(&self, feature: &str) -> bool {
        self.features.iter().any(|known| known == feature)
    }

    pub fn relay_features(&self) -> RelayFeatures {
        RelayFeatures::read(self.features.iter().map(|feature| feature.as_str()))
    }

    /// Whether owning alone lets `user` do more. In Relay the owner is an administrator like others; `owner_id` says who.
    pub fn is_owner(&self, user: Option<Id>) -> bool {
        user == Some(self.owner_id) && !self.relay_features().relay
    }

    pub fn nsfw_level(&self) -> u32 {
        if self.nsfw {
            guild_nsfw_level::AGE_RESTRICTED
        } else {
            guild_nsfw_level::SAFE
        }
    }

    pub fn max_emojis(&self) -> f64 {
        if self.has_feature(guild_features::UNLIMITED_EMOJI) {
            return f64::INFINITY;
        }
        self.limit("max_guild_emojis", MAX_GUILD_EMOJIS.into())
    }

    pub fn max_stickers(&self) -> f64 {
        if self.has_feature(guild_features::UNLIMITED_STICKERS) {
            return f64::INFINITY;
        }
        self.limit("max_guild_stickers", MAX_GUILD_STICKERS.into())
    }

    pub fn max_emoji_size(&self) -> f64 {
        self.limit("emoji_max_size", EMOJI_MAX_SIZE.into())
    }

    pub fn max_sticker_size(&self) -> f64 {
        self.limit("sticker_max_size", STICKER_MAX_SIZE.into())
    }

    fn limit(&self, key: &'static str, fallback: f64) -> f64 {
        resolve_guild_limit(key, fallback, &LimitContext { traits: Vec::new(), guild_features: self.features.to_vec() })
    }

    pub fn clone_emoji_allowed(&self) -> bool {
        self.has_feature(guild_features::CLONE_EMOJI_ENABLED)
    }

    pub fn clone_sticker_allowed(&self) -> bool {
        self.has_feature(guild_features::CLONE_STICKER_ENABLED)
    }

    pub fn is_large_guild(&self) -> bool {
        self.has_feature(guild_features::LARGE_GUILD_OVERRIDE)
            || self.has_feature(guild_features::VERY_LARGE_GUILD)
            || self.member_count > gateway_constants::LARGE_GUILD_THRESHOLD
    }

    pub fn effective_message_notifications(&self) -> i64 {
        if self.is_large_guild() {
            message_notifications::ONLY_MENTIONS
        } else {
            self.default_message_notifications
        }
    }
}
