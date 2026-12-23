// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/limits/src

//! How much of everything somebody may have, as the server's description of itself says. Limits have the names of
//! `constants::limit_config_metadata::LIMIT_KEYS`; a feature is a limit of 0 or 1.

use crate::constants::limit_config_metadata::{limit_key_scopes, LIMIT_KEYS};
use crate::constants::limit_constants::*;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use view::Str;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Filter {
    pub traits: Vec<Str>,
    pub guild_features: Vec<Str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    pub id: Str,
    pub filters: Filter,
    pub limits: BTreeMap<Str, f64>,
}

/// `LimitConfigSnapshot`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub trait_definitions: Vec<Str>,
    pub rules: Vec<Rule>,
}

/// Whose limits are asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Who {
    pub traits: Vec<Str>,
    pub guild_features: Vec<Str>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Evaluate {
    #[default]
    User,
    Guild,
}

impl Snapshot {
    /// The `limits` of the server's description. Version 2 names only what is not as usual: `expandWireFormat`.
    pub fn read(wire: &Value) -> Option<Snapshot> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Wire {
            #[serde(default)]
            trait_definitions: Vec<Str>,
            rules: Vec<WireRule>,
        }
        #[derive(Deserialize)]
        struct WireRule {
            id: Str,
            #[serde(default)]
            filters: Option<Filter>,
            #[serde(default)]
            overrides: BTreeMap<Str, f64>,
            #[serde(default)]
            limits: BTreeMap<Str, f64>,
        }
        let short = wire["version"] == 2 && wire.get("defaultsHash").is_some();
        let wire = Wire::deserialize(wire).ok()?;
        let expand = |rule: WireRule| {
            let mut limits = rule.limits;
            if short {
                limits = LIMIT_KEYS.iter().map(|key| (Str::from(*key), restricted_default(key))).collect();
                limits.extend(rule.overrides);
            }
            Rule { id: rule.id, filters: rule.filters.unwrap_or_default(), limits }
        };
        Some(Snapshot {
            trait_definitions: wire.trait_definitions,
            rules: wire.rules.into_iter().map(expand).collect(),
        })
    }

    /// `resolveLimit`: rules with more conditions come later, and of two that both apply the higher number wins.
    pub fn resolve(&self, who: &Who, key: &str, evaluate: Evaluate) -> f64 {
        let scope = limit_key_scopes::ENTRIES.iter().find(|(name, _)| *name == key).map_or("", |(_, scope)| scope);
        let mut rules: Vec<_> = self.rules.iter().filter(|rule| rule.filters.matches(who)).collect();
        rules.sort_by_key(|rule| rule.filters.traits.len() + rule.filters.guild_features.len());
        rules.iter().fold(restricted_default(key), |resolved, rule| {
            let (of_traits, of_guild) = (!rule.filters.traits.is_empty(), !rule.filters.guild_features.is_empty());
            let applies = match (evaluate, scope) {
                (_, "both") => true,
                (Evaluate::User, scope) => scope == "user",
                (Evaluate::Guild, "user") => !of_guild,
                (Evaluate::Guild, _) => of_guild || !of_traits,
            };
            match rule.limits.get(key) {
                Some(&value) if applies && value.is_finite() && value >= 0.0 => {
                    if of_traits || of_guild {
                        resolved.max(value)
                    } else {
                        value
                    }
                }
                _ => resolved,
            }
        })
    }
}

impl Filter {
    fn matches(&self, who: &Who) -> bool {
        self.traits.iter().all(|asked| who.traits.iter().any(|has| has.to_lowercase() == asked.to_lowercase()))
            && self.guild_features.iter().all(|asked| who.guild_features.contains(asked))
    }
}

/// `DEFAULT_RESTRICTED_LIMITS`
pub fn restricted_default(key: &str) -> f64 {
    f64::from(match key {
        "avatar_max_size" => AVATAR_MAX_SIZE,
        "emoji_max_size" => EMOJI_MAX_SIZE,
        "feature_custom_notification_sounds" => 1,
        "guild_visit_history_days_unverified" => 30,
        "max_attachment_file_size" => ATTACHMENT_MAX_SIZE_NON_PREMIUM,
        "max_attachments_per_message" => MAX_ATTACHMENTS_PER_MESSAGE,
        "max_bio_length" => MAX_BIO_LENGTH,
        "max_bookmarks" => MAX_BOOKMARKS_NON_PREMIUM,
        "max_bot_attachment_file_size" => ATTACHMENT_MAX_SIZE_BOT,
        "max_camera_resolution" => MAX_CAMERA_RESOLUTION,
        "max_channels_per_category" => MAX_CHANNELS_PER_CATEGORY,
        "max_custom_backgrounds" => 1,
        "max_embeds_per_message" => MAX_EMBEDS_PER_MESSAGE,
        "max_favorite_meme_tags" => MAX_FAVORITE_MEME_TAGS,
        "max_favorite_memes" => MAX_FAVORITE_MEMES_NON_PREMIUM,
        "max_group_dm_recipients" => MAX_GROUP_DM_RECIPIENTS,
        "max_group_dms_per_user" => MAX_GROUP_DMS_PER_USER,
        "max_guild_channels" => MAX_GUILD_CHANNELS,
        "max_guild_emojis" => MAX_GUILD_EMOJIS,
        "max_guild_emojis_animated_more" => MAX_GUILD_EMOJIS_ANIMATED_MORE_EMOJI,
        "max_guild_emojis_animated" => MAX_GUILD_EMOJIS_ANIMATED,
        "max_guild_emojis_static_more" => MAX_GUILD_EMOJIS_STATIC_MORE_EMOJI,
        "max_guild_emojis_static" => MAX_GUILD_EMOJIS_STATIC,
        "max_guild_invites" => MAX_GUILD_INVITES,
        "max_guild_members" => MAX_GUILD_MEMBERS,
        "max_guild_roles" => MAX_GUILD_ROLES,
        "max_guild_stickers_more" => MAX_GUILD_STICKERS_MORE_STICKERS,
        "max_guild_stickers" => MAX_GUILD_STICKERS,
        "max_guild_visits" => 10,
        "max_guilds" => 100,
        "max_message_length" => MAX_MESSAGE_LENGTH_NON_PREMIUM,
        "max_poll_question_length" => MAX_POLL_QUESTION_LENGTH,
        "max_poll_answers" => MAX_POLL_ANSWERS,
        "max_poll_answer_length" => MAX_POLL_ANSWER_LENGTH,
        "max_poll_votes_per_answer" => MAX_POLL_VOTES_PER_ANSWER,
        "max_poll_duration_hours" => MAX_POLL_DURATION_HOURS,
        "max_private_channels_per_user" => MAX_PRIVATE_CHANNELS_PER_USER,
        "max_reactions_per_message" => MAX_REACTIONS_PER_MESSAGE,
        "max_relationships" => MAX_RELATIONSHIPS,
        "max_screen_share_bitrate" => MAX_SCREEN_SHARE_BITRATE,
        "max_screen_share_frame_rate" => MAX_SCREEN_SHARE_FRAME_RATE,
        "max_screen_share_resolution" => MAX_SCREEN_SHARE_RESOLUTION,
        "max_users_per_message_reaction" => MAX_USERS_PER_MESSAGE_REACTION,
        "max_voice_message_duration" => MAX_VOICE_MESSAGE_DURATION,
        "max_webhooks_per_channel" => MAX_WEBHOOKS_PER_CHANNEL,
        "max_webhooks_per_guild" => MAX_WEBHOOKS_PER_GUILD,
        "sticker_max_size" => STICKER_MAX_SIZE,
        // The other features are off.
        _ => 0,
    })
}

/// `DEFAULT_STOCK_LIMITS`
pub fn stock_default(key: &str) -> f64 {
    f64::from(match key {
        "feature_guild_create" => 0,
        _ if key.starts_with("feature_") && LIMIT_KEYS.contains(&key) => 1,
        "max_attachment_file_size" => ATTACHMENT_MAX_SIZE_PREMIUM,
        "max_bookmarks" => MAX_BOOKMARKS_PREMIUM,
        "max_custom_backgrounds" => 15,
        "max_favorite_memes" => MAX_FAVORITE_MEMES_PREMIUM,
        "max_guilds" => 200,
        "max_message_length" => MAX_MESSAGE_LENGTH_PREMIUM,
        _ => return restricted_default(key),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rule(traits: &[&str], features: &[&str], key: &str, value: f64) -> Rule {
        let all = |names: &[&str]| names.iter().map(|name| Str::from(name.to_string())).collect();
        Rule {
            filters: Filter { traits: all(traits), guild_features: all(features) },
            limits: BTreeMap::from([(key.to_string().into(), value)]),
            ..Default::default()
        }
    }
    fn who(traits: &[&'static str], features: &[&'static str]) -> Who {
        let all = |names: &[&'static str]| names.iter().map(|name| Str::from(*name)).collect();
        Who { traits: all(traits), guild_features: all(features) }
    }

    #[test]
    fn defaults_cover_every_limit() {
        for key in LIMIT_KEYS.iter().filter(|key| !key.starts_with("feature_")) {
            assert!(restricted_default(key) > 0.0 && stock_default(key) >= restricted_default(key), "{key}");
        }
        let nothing = Snapshot::default();
        assert_eq!(nothing.resolve(&Who::default(), "max_screen_share_resolution", Evaluate::User), 720.0);
        assert_eq!(stock_default("feature_guild_create"), 0.0);
        assert_eq!(stock_default("feature_animated_avatar"), 1.0);
    }

    #[test]
    fn the_rules_of_the_source_tests() {
        let snapshot = |rules| Snapshot { rules, ..Default::default() };
        let guilds = snapshot(vec![
            rule(&["special"], &[], "max_guilds", 150.0),
            rule(&["Premium"], &[], "max_guilds", 200.0),
            rule(&[], &[], "max_guilds", 50.0),
        ]);
        let of = |traits| guilds.resolve(&who(traits, &[]), "max_guilds", Evaluate::User);
        assert_eq!((of(&[]), of(&["special"]), of(&["premium", "special"])), (50.0, 150.0, 200.0));

        let emoji = snapshot(vec![
            rule(&["premium"], &["MORE_EMOJI"], "max_guild_emojis", 500.0),
            rule(&["premium"], &[], "max_guild_emojis", 100.0),
            rule(&[], &[], "max_guild_emojis", 50.0),
        ]);
        let of = |features, evaluate| emoji.resolve(&who(&["premium"], features), "max_guild_emojis", evaluate);
        assert_eq!((of(&["MORE_EMOJI"], Evaluate::Guild), of(&["more_emoji"], Evaluate::Guild)), (500.0, 50.0));
        // A limit of communities is not asked for a person.
        assert_eq!(of(&["MORE_EMOJI"], Evaluate::User), restricted_default("max_guild_emojis"));
    }

    #[test]
    fn reads_the_wire_format() {
        let wire = json!({"version": 2, "traitDefinitions": ["premium"], "defaultsHash": "x", "rules": [
            {"id": "default", "overrides": {"max_guilds": 7}},
            {"id": "premium", "filters": {"traits": ["premium"]}, "overrides": {"max_message_length": 4000}},
        ]});
        let snapshot = Snapshot::read(&wire).unwrap();
        let premium = who(&["premium"], &[]);
        // What a rule does not name has its usual value there, and so wins over a lower general one.
        assert_eq!(snapshot.resolve(&premium, "max_guilds", Evaluate::User), 100.0);
        assert_eq!(snapshot.resolve(&premium, "max_message_length", Evaluate::User), 4000.0);
        assert_eq!(snapshot.resolve(&Who::default(), "max_guilds", Evaluate::User), 7.0);
    }
}
