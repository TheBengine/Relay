// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/{GuildConstants,GuildVerificationRules,StageConstants,ChannelConstants,
// StatusConstants,BotPermissionUtils,DiscoveryConstants}.ts

//! Communities and their channels.

use crate::constants::channel_constants::{channel_types, message_types as message};
use crate::constants::discovery_constants::{DISCOVERY_TAG_MAX_LENGTH, DISCOVERY_TAG_MIN_LENGTH};
use crate::constants::guild_constants::{guild_features, guild_verification_level as level};
use crate::constants::guild_verification_rules::*;
use crate::constants::limit_constants::*;
use crate::constants::status_constants::status_types;
use crate::perm::Permissions;
use crate::text::utf16_len;

/// `getEffectiveGuildVerificationLevel`: a community that everybody can find asks for a little at least.
pub fn effective_verification_level(chosen: u32, is_discoverable: bool) -> u32 {
    chosen.min(level::HIGH).max(if is_discoverable { level::LOW } else { 0 })
}

/// `isExemptFromGuildVerification`
pub fn is_exempt_from_verification(chosen: u32, is_owner: bool, is_bot: bool, has_roles: bool) -> bool {
    is_owner || chosen == level::NONE || is_bot || has_roles
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wait {
    /// Until then, in milliseconds since 1970.
    AccountTooNew(f64),
    NotMemberLongEnough(f64),
}

/// `getGuildVerificationWait`
pub fn verification_wait(chosen: u32, account_created: f64, joined: Option<f64>, now: f64) -> Option<Wait> {
    let old_enough = account_created + f64::from(GUILD_VERIFICATION_MIN_ACCOUNT_AGE_MS);
    if chosen >= level::MEDIUM && old_enough > now {
        return Some(Wait::AccountTooNew(old_enough));
    }
    let long_enough = joined? + f64::from(GUILD_VERIFICATION_MIN_MEMBERSHIP_MS);
    (chosen >= level::HIGH && long_enough > now).then_some(Wait::NotMemberLongEnough(long_enough))
}

pub fn requires_mfa<'a>(features: impl IntoIterator<Item = &'a str>) -> bool {
    features.into_iter().any(|feature| matches!(feature, guild_features::VERIFIED | guild_features::PARTNERED))
}

/// `getMaxVoiceChannelBitrate`
pub fn max_voice_bitrate<'a>(features: impl IntoIterator<Item = &'a str>) -> u32 {
    let of = |feature| match feature {
        guild_features::AUDIO_BITRATE_384_KBPS => VOICE_CHANNEL_BITRATE_MAX_384_KBPS,
        guild_features::AUDIO_BITRATE_256_KBPS => VOICE_CHANNEL_BITRATE_MAX_256_KBPS,
        guild_features::AUDIO_BITRATE_128_KBPS => VOICE_CHANNEL_BITRATE_MAX_128_KBPS,
        _ => VOICE_CHANNEL_BITRATE_MAX_STANDARD,
    };
    features.into_iter().map(of).fold(VOICE_CHANNEL_BITRATE_MAX_STANDARD, u32::max)
}

/// `resolveVoiceChannelBitrate`
pub fn voice_bitrate<'a>(chosen: Option<f64>, features: impl IntoIterator<Item = &'a str>) -> u32 {
    match chosen.filter(|rate| rate.is_finite() && *rate > 0.0) {
        Some(rate) => (rate.round() as u32).max(VOICE_CHANNEL_BITRATE_MIN).min(max_voice_bitrate(features)),
        None => VOICE_CHANNEL_BITRATE_DEFAULT,
    }
}

/// `isGuildVoiceLikeChannelType`
pub fn is_voice_like(kind: u32) -> bool {
    matches!(kind, channel_types::GUILD_VOICE | channel_types::GUILD_STAGE_VOICE)
}

/// `isMessageTypeDeletable`
pub fn is_deletable(kind: u32) -> bool {
    matches!(
        kind,
        message::DEFAULT
            | message::REPLY
            | message::CHANNEL_PINNED_MESSAGE
            | message::USER_JOIN
            | message::CHANNEL_FOLLOW_ADD
            | message::THREAD_CREATED
            | message::STAGE_START
            | message::STAGE_END
            | message::STAGE_SPEAKER
            | message::STAGE_RAISE_HAND
            | message::STAGE_TOPIC
            | message::POLL_RESULT
    )
}

pub fn is_stage_moderator(may: Permissions) -> bool {
    let before_there_was_one =
        Permissions::of(&[Permissions::MANAGE_CHANNELS, Permissions::MUTE_MEMBERS, Permissions::MOVE_MEMBERS]);
    [Permissions::ADMINISTRATOR, Permissions::MODERATE_STAGE, before_there_was_one].iter().any(|asked| may.has(*asked))
}

pub fn can_manage_stage_speakers(may: Permissions) -> bool {
    is_stage_moderator(may) || may.has(Permissions::MUTE_MEMBERS)
}

/// `normalizeStatus`: anything else is offline.
pub fn status(text: &str) -> &'static str {
    let known = status_types::ENTRIES.iter().find(|(_, status)| *status == text);
    known.map_or(status_types::OFFLINE, |(_, status)| status)
}

pub fn is_offline(status: &str) -> bool {
    matches!(status, status_types::OFFLINE | status_types::INVISIBLE)
}

/// `canAuthorizeBotInvite`
pub fn can_authorize_bot(may: Permissions, requested: Permissions) -> bool {
    let requested = requested & (Permissions::ALL - Permissions::THREADS);
    let administrator = may.has(Permissions::ADMINISTRATOR);
    (administrator || may.has(Permissions::MANAGE_GUILD)) && (administrator || may.has(requested))
}

pub fn normalize_discovery_tag(tag: &str) -> String {
    tag.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub fn is_discovery_tag(tag: &str) -> bool {
    let tag = normalize_discovery_tag(tag);
    let letter = |c: char| c.is_alphanumeric();
    (DISCOVERY_TAG_MIN_LENGTH..=DISCOVERY_TAG_MAX_LENGTH).contains(&(utf16_len(&tag) as u32))
        && tag.starts_with(letter)
        && tag.chars().all(|c| letter(c) || " -_+&".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_for_a_new_member() {
        let minute = 60_000.0;
        assert_eq!(verification_wait(level::LOW, 0.0, Some(0.0), 0.0), None);
        assert_eq!(verification_wait(level::MEDIUM, 0.0, None, minute), Some(Wait::AccountTooNew(5.0 * minute)));
        let high = |now| verification_wait(level::HIGH, 0.0, Some(minute), now);
        assert_eq!(high(6.0 * minute), Some(Wait::NotMemberLongEnough(11.0 * minute)));
        assert_eq!(high(11.0 * minute), None);
        assert_eq!(
            (effective_verification_level(9, false), effective_verification_level(0, true)),
            (level::HIGH, level::LOW)
        );
    }

    #[test]
    fn bitrates() {
        assert_eq!(voice_bitrate(None, []), 64_000);
        assert_eq!(voice_bitrate(Some(1.0), []), 8_000);
        assert_eq!(voice_bitrate(Some(500_000.0), []), 96_000);
        assert_eq!(voice_bitrate(Some(500_000.0), ["AUDIO_BITRATE_256_KBPS", "AUDIO_BITRATE_128_KBPS"]), 256_000);
    }

    #[test]
    fn words_and_permissions() {
        assert_eq!((status("dnd"), status("away")), ("dnd", "offline"));
        assert!(is_discovery_tag("  Board   Games ") && !is_discovery_tag("a") && !is_discovery_tag("-ab"));
        let manager = Permissions::MANAGE_GUILD;
        assert!(
            can_authorize_bot(manager, Permissions::default()) && !can_authorize_bot(manager, Permissions::BAN_MEMBERS)
        );
        assert!(can_authorize_bot(Permissions::ADMINISTRATOR, Permissions::BAN_MEMBERS));
        assert!(!is_stage_moderator(Permissions::MUTE_MEMBERS) && can_manage_stage_speakers(Permissions::MUTE_MEMBERS));
    }
}
