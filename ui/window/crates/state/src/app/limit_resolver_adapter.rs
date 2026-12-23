// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/utils/LimitResolverAdapter.ts and packages/limits/src

use super::limit_context;
pub use super::limit_context::LimitContext;
use super::runtime_config::runtime_config;
use super::runtime_config_snapshot::{LimitConfigSnapshot, LimitFilter, LimitRule};
use base::constants::limit_config_metadata::limit_key_scopes;
use base::constants::limit_constants as limits;
use base::Str;

const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// What applies where no rule of the server says otherwise.
pub const DEFAULT_RESTRICTED_LIMITS: &[(&str, f64)] = &[
    ("avatar_max_size", limits::AVATAR_MAX_SIZE as f64),
    ("emoji_max_size", limits::EMOJI_MAX_SIZE as f64),
    ("feature_animated_avatar", 0.0),
    ("feature_animated_banner", 0.0),
    ("feature_custom_discriminator", 0.0),
    ("feature_custom_notification_sounds", 1.0),
    ("feature_early_access", 0.0),
    ("feature_global_expressions", 0.0),
    ("feature_guild_create", 0.0),
    ("feature_higher_video_quality", 0.0),
    ("feature_per_guild_profiles", 0.0),
    ("feature_voice_entrance_sounds", 0.0),
    ("guild_visit_history_days_unverified", 30.0),
    ("max_attachment_file_size", limits::ATTACHMENT_MAX_SIZE_NON_PREMIUM as f64),
    ("max_attachments_per_message", limits::MAX_ATTACHMENTS_PER_MESSAGE as f64),
    ("max_bio_length", limits::MAX_BIO_LENGTH as f64),
    ("max_bookmarks", limits::MAX_BOOKMARKS_NON_PREMIUM as f64),
    ("max_bot_attachment_file_size", limits::ATTACHMENT_MAX_SIZE_BOT as f64),
    ("max_camera_resolution", limits::MAX_CAMERA_RESOLUTION as f64),
    ("max_channels_per_category", limits::MAX_CHANNELS_PER_CATEGORY as f64),
    ("max_custom_backgrounds", 1.0),
    ("max_embeds_per_message", limits::MAX_EMBEDS_PER_MESSAGE as f64),
    ("max_favorite_meme_tags", limits::MAX_FAVORITE_MEME_TAGS as f64),
    ("max_favorite_memes", limits::MAX_FAVORITE_MEMES_NON_PREMIUM as f64),
    ("max_group_dm_recipients", limits::MAX_GROUP_DM_RECIPIENTS as f64),
    ("max_group_dms_per_user", limits::MAX_GROUP_DMS_PER_USER as f64),
    ("max_guild_channels", limits::MAX_GUILD_CHANNELS as f64),
    ("max_guild_emojis", limits::MAX_GUILD_EMOJIS as f64),
    ("max_guild_emojis_animated_more", limits::MAX_GUILD_EMOJIS_ANIMATED_MORE_EMOJI as f64),
    ("max_guild_emojis_animated", limits::MAX_GUILD_EMOJIS_ANIMATED as f64),
    ("max_guild_emojis_static_more", limits::MAX_GUILD_EMOJIS_STATIC_MORE_EMOJI as f64),
    ("max_guild_emojis_static", limits::MAX_GUILD_EMOJIS_STATIC as f64),
    ("max_guild_invites", limits::MAX_GUILD_INVITES as f64),
    ("max_guild_members", limits::MAX_GUILD_MEMBERS as f64),
    ("max_guild_roles", limits::MAX_GUILD_ROLES as f64),
    ("max_guild_stickers_more", limits::MAX_GUILD_STICKERS_MORE_STICKERS as f64),
    ("max_guild_stickers", limits::MAX_GUILD_STICKERS as f64),
    ("max_guild_visits", 10.0),
    ("max_guilds", 100.0),
    ("max_message_length", limits::MAX_MESSAGE_LENGTH_NON_PREMIUM as f64),
    ("max_poll_question_length", limits::MAX_POLL_QUESTION_LENGTH as f64),
    ("max_poll_answers", limits::MAX_POLL_ANSWERS as f64),
    ("max_poll_answer_length", limits::MAX_POLL_ANSWER_LENGTH as f64),
    ("max_poll_votes_per_answer", limits::MAX_POLL_VOTES_PER_ANSWER as f64),
    ("max_poll_duration_hours", limits::MAX_POLL_DURATION_HOURS as f64),
    ("max_private_channels_per_user", limits::MAX_PRIVATE_CHANNELS_PER_USER as f64),
    ("max_reactions_per_message", limits::MAX_REACTIONS_PER_MESSAGE as f64),
    ("max_relationships", limits::MAX_RELATIONSHIPS as f64),
    ("max_screen_share_bitrate", limits::MAX_SCREEN_SHARE_BITRATE as f64),
    ("max_screen_share_frame_rate", limits::MAX_SCREEN_SHARE_FRAME_RATE as f64),
    ("max_screen_share_resolution", limits::MAX_SCREEN_SHARE_RESOLUTION as f64),
    ("max_users_per_message_reaction", limits::MAX_USERS_PER_MESSAGE_REACTION as f64),
    ("max_voice_message_duration", limits::MAX_VOICE_MESSAGE_DURATION as f64),
    ("max_webhooks_per_channel", limits::MAX_WEBHOOKS_PER_CHANNEL as f64),
    ("max_webhooks_per_guild", limits::MAX_WEBHOOKS_PER_GUILD as f64),
    ("sticker_max_size", limits::STICKER_MAX_SIZE as f64),
];

/// What applies while the limits of the server are unknown.
pub const DEFAULT_STOCK_LIMITS: &[(&str, f64)] = &[
    ("avatar_max_size", limits::AVATAR_MAX_SIZE as f64),
    ("emoji_max_size", limits::EMOJI_MAX_SIZE as f64),
    ("feature_animated_avatar", 1.0),
    ("feature_animated_banner", 1.0),
    ("feature_custom_discriminator", 1.0),
    ("feature_custom_notification_sounds", 1.0),
    ("feature_early_access", 1.0),
    ("feature_global_expressions", 1.0),
    ("feature_guild_create", 0.0),
    ("feature_higher_video_quality", 1.0),
    ("feature_per_guild_profiles", 1.0),
    ("feature_voice_entrance_sounds", 1.0),
    ("guild_visit_history_days_unverified", 30.0),
    ("max_attachment_file_size", limits::ATTACHMENT_MAX_SIZE_PREMIUM as f64),
    ("max_attachments_per_message", limits::MAX_ATTACHMENTS_PER_MESSAGE as f64),
    ("max_bio_length", limits::MAX_BIO_LENGTH as f64),
    ("max_bookmarks", limits::MAX_BOOKMARKS_PREMIUM as f64),
    ("max_bot_attachment_file_size", limits::ATTACHMENT_MAX_SIZE_BOT as f64),
    ("max_camera_resolution", limits::MAX_CAMERA_RESOLUTION as f64),
    ("max_channels_per_category", limits::MAX_CHANNELS_PER_CATEGORY as f64),
    ("max_custom_backgrounds", 15.0),
    ("max_embeds_per_message", limits::MAX_EMBEDS_PER_MESSAGE as f64),
    ("max_favorite_meme_tags", limits::MAX_FAVORITE_MEME_TAGS as f64),
    ("max_favorite_memes", limits::MAX_FAVORITE_MEMES_PREMIUM as f64),
    ("max_group_dm_recipients", limits::MAX_GROUP_DM_RECIPIENTS as f64),
    ("max_group_dms_per_user", limits::MAX_GROUP_DMS_PER_USER as f64),
    ("max_guild_channels", limits::MAX_GUILD_CHANNELS as f64),
    ("max_guild_emojis", limits::MAX_GUILD_EMOJIS as f64),
    ("max_guild_emojis_animated_more", limits::MAX_GUILD_EMOJIS_ANIMATED_MORE_EMOJI as f64),
    ("max_guild_emojis_animated", limits::MAX_GUILD_EMOJIS_ANIMATED as f64),
    ("max_guild_emojis_static_more", limits::MAX_GUILD_EMOJIS_STATIC_MORE_EMOJI as f64),
    ("max_guild_emojis_static", limits::MAX_GUILD_EMOJIS_STATIC as f64),
    ("max_guild_invites", limits::MAX_GUILD_INVITES as f64),
    ("max_guild_members", limits::MAX_GUILD_MEMBERS as f64),
    ("max_guild_roles", limits::MAX_GUILD_ROLES as f64),
    ("max_guild_stickers_more", limits::MAX_GUILD_STICKERS_MORE_STICKERS as f64),
    ("max_guild_stickers", limits::MAX_GUILD_STICKERS as f64),
    ("max_guild_visits", 10.0),
    ("max_guilds", 200.0),
    ("max_message_length", limits::MAX_MESSAGE_LENGTH_PREMIUM as f64),
    ("max_poll_question_length", limits::MAX_POLL_QUESTION_LENGTH as f64),
    ("max_poll_answers", limits::MAX_POLL_ANSWERS as f64),
    ("max_poll_answer_length", limits::MAX_POLL_ANSWER_LENGTH as f64),
    ("max_poll_votes_per_answer", limits::MAX_POLL_VOTES_PER_ANSWER as f64),
    ("max_poll_duration_hours", limits::MAX_POLL_DURATION_HOURS as f64),
    ("max_private_channels_per_user", limits::MAX_PRIVATE_CHANNELS_PER_USER as f64),
    ("max_reactions_per_message", limits::MAX_REACTIONS_PER_MESSAGE as f64),
    ("max_relationships", limits::MAX_RELATIONSHIPS as f64),
    ("max_screen_share_bitrate", limits::MAX_SCREEN_SHARE_BITRATE as f64),
    ("max_screen_share_frame_rate", limits::MAX_SCREEN_SHARE_FRAME_RATE as f64),
    ("max_screen_share_resolution", limits::MAX_SCREEN_SHARE_RESOLUTION as f64),
    ("max_users_per_message_reaction", limits::MAX_USERS_PER_MESSAGE_REACTION as f64),
    ("max_voice_message_duration", limits::MAX_VOICE_MESSAGE_DURATION as f64),
    ("max_webhooks_per_channel", limits::MAX_WEBHOOKS_PER_CHANNEL as f64),
    ("max_webhooks_per_guild", limits::MAX_WEBHOOKS_PER_GUILD as f64),
    ("sticker_max_size", limits::STICKER_MAX_SIZE as f64),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvaluationContext {
    User,
    Guild,
}

fn of(table: &[(&str, f64)], key: &str) -> Option<f64> {
    table.iter().find(|(name, _)| *name == key).map(|(_, value)| *value)
}

fn rule_matches(filters: Option<&LimitFilter>, context: &LimitContext) -> bool {
    let Some(filters) = filters else { return true };
    let trait_there = |wanted: &Str| context.traits.iter().any(|have| have.to_lowercase() == wanted.to_lowercase());
    filters.traits.iter().all(trait_there) && filters.guild_features.iter().all(|wanted| context.guild_features.contains(wanted))
}

fn should_apply(scope: &str, evaluation: EvaluationContext, has_trait_filters: bool, has_guild_filters: bool) -> bool {
    match (evaluation, scope) {
        (_, "both") => true,
        (EvaluationContext::User, scope) => scope == "user",
        (EvaluationContext::Guild, "user") => !has_guild_filters,
        (EvaluationContext::Guild, _) => has_guild_filters || !has_trait_filters,
    }
}

/// `resolveLimit` of the package: rules for fewer people first, then the more generous one wins.
pub fn resolve_limit_in(snapshot: &LimitConfigSnapshot, context: &LimitContext, key: &str, evaluation: EvaluationContext) -> f64 {
    let specificity = |rule: &&LimitRule| rule.filters.as_ref().map_or(0, |by| by.traits.len() + by.guild_features.len());
    let mut resolved = of(DEFAULT_RESTRICTED_LIMITS, key).unwrap_or(f64::NAN);
    let scope = limit_key_scopes::ENTRIES.iter().find(|(name, _)| *name == key).map_or("", |(_, scope)| scope);
    let mut rules: Vec<&LimitRule> = snapshot.rules.iter().collect();
    rules.sort_by_key(specificity);
    for rule in rules {
        let value = match rule.limits.get(key) {
            Some(value) if value.is_finite() && *value >= 0.0 && rule_matches(rule.filters.as_ref(), context) => *value,
            _ => continue,
        };
        let by_trait = rule.filters.as_ref().is_some_and(|by| !by.traits.is_empty());
        let by_guild = rule.filters.as_ref().is_some_and(|by| !by.guild_features.is_empty());
        if should_apply(scope, evaluation, by_trait, by_guild) {
            resolved = if by_trait || by_guild { resolved.max(value) } else { value };
        }
    }
    resolved
}

/// `LimitResolver.resolve` with a context.
pub fn resolve_limit(key: &'static str, fallback: f64, context: &LimitContext) -> f64 {
    let Some(snapshot) = runtime_config().get_snapshot_or_null() else { return fallback };
    let resolved = resolve_limit_in(&snapshot.limits, context, key, EvaluationContext::User);
    if !resolved.is_finite() || resolved < 0.0 {
        return fallback;
    }
    resolved.floor().min(MAX_SAFE_INTEGER)
}

/// `LimitResolver.resolve` without a context: for me, where I am now.
pub fn resolve(key: &'static str, fallback: f64) -> f64 {
    resolve_limit(key, fallback, &limit_context::current())
}

/// The same with `evaluationContext: 'guild'`.
pub fn resolve_guild_limit(key: &'static str, fallback: f64, context: &LimitContext) -> f64 {
    let resolved = resolve_limit_in(&runtime_config().limits(), context, key, EvaluationContext::Guild);
    if !resolved.is_finite() || resolved < 0.0 {
        return fallback;
    }
    resolved.floor()
}

pub fn resolve_stock(key: &'static str, fallback: f64) -> f64 {
    resolve_limit(key, fallback, &limit_context::stock())
}

pub fn resolve_restricted(key: &'static str, fallback: f64) -> f64 {
    resolve_limit(key, fallback, &limit_context::restricted())
}

/// `DEFAULT_STOCK_LIMITS`
pub fn stock_limit(key: &'static str) -> f64 {
    of(DEFAULT_STOCK_LIMITS, key).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(filters: Option<(&[&'static str], &[&'static str])>, limits: &[(&'static str, f64)]) -> LimitRule {
        let list = |list: &[&'static str]| list.iter().map(|item| Str::Static(item)).collect();
        LimitRule {
            id: "r".into(),
            filters: filters.map(|(traits, features)| LimitFilter { traits: list(traits), guild_features: list(features) }),
            limits: limits.iter().map(|(key, value)| (Str::Static(key), *value)).collect(),
        }
    }

    #[test]
    fn rules_by_how_special_they_are() {
        let snapshot = LimitConfigSnapshot {
            rules: vec![
                rule(Some((&["Premium"], &[])), &[("max_message_length", 4000.0), ("max_guild_emojis", 900.0)]),
                rule(None, &[("max_message_length", 3000.0), ("max_guild_emojis", 100.0), ("max_guilds", -1.0)]),
                rule(Some((&[], &["BIG"])), &[("max_message_length", 500.0), ("max_guild_emojis", 700.0), ("max_guilds", 5000.0)]),
            ],
            ..Default::default()
        };
        let nobody = LimitContext::default();
        let mine = LimitContext { traits: vec!["premium".into()], guild_features: vec!["BIG".into()] };
        let user = |key, context| resolve_limit_in(&snapshot, context, key, EvaluationContext::User);
        let guild = |key, context| resolve_limit_in(&snapshot, context, key, EvaluationContext::Guild);
        assert_eq!(user("max_message_length", &nobody), 3000.0);
        assert_eq!(user("max_message_length", &mine), 4000.0, "never less than the general rule");
        assert_eq!(user("max_guilds", &nobody), 100.0, "a negative limit does not count");
        assert_eq!(user("max_guild_emojis", &mine), f64::from(limits::MAX_GUILD_EMOJIS), "a limit of communities, asked for a person");
        assert_eq!(guild("max_guild_emojis", &mine), 700.0, "traits do not raise limits of communities");
        assert_eq!(guild("max_guilds", &mine), 100.0);
        assert_eq!(stock_limit("max_guilds"), 200.0);
    }
}
