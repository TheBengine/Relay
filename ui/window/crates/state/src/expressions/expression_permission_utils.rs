// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/ExpressionPermissionUtils.ts

//! Whether an emoji or a sticker may be used in a place. Relay sells nothing, so what the source locks for who does
//! not pay is not offered here and nothing says why (`shouldShowPremiumFeatures` is false).

use crate::app::limit_resolver_adapter::resolve;
use crate::emoji::emoji_types::FlatEmoji;
use crate::expressions::guild_sticker::GuildSticker;
use crate::permissions::permission::On;
use crate::permissions::permission_utils::format_permission_label;
use crate::{permission, Channel};
use base::{tr, Id, Permissions, Str};
use std::rc::Rc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AvailabilityCheck {
    pub can_use: bool,
    pub is_locked_by_permission: bool,
    pub lock_reason: Option<Str>,
}

pub fn has_global_expressions_enabled() -> bool {
    resolve("feature_global_expressions", 0.0) > 0.0
}

fn check_availability(
    of_guild: Id,
    channel_id: Option<Id>,
    here: Option<Id>,
    needed: Permissions,
    reason: fn(Str) -> Str,
) -> AvailabilityCheck {
    let usable = |can_use| AvailabilityCheck { can_use, ..Default::default() };
    if here == Some(of_guild) {
        return usable(true);
    }
    if here.is_some() && !permission().can(needed, On::either(channel_id, here)) {
        let lock_reason = Some(reason(format_permission_label(needed, false)));
        return AvailabilityCheck { can_use: false, is_locked_by_permission: true, lock_reason };
    }
    usable(has_global_expressions_enabled())
}

pub fn check_emoji_availability(emoji: &FlatEmoji, channel: Option<&Channel>) -> AvailabilityCheck {
    check_emoji_availability_with_guild_fallback(emoji, channel, None)
}

pub fn check_role_icon_emoji_availability(emoji: &FlatEmoji, guild_id: Id) -> AvailabilityCheck {
    AvailabilityCheck { can_use: emoji.guild_id.is_none_or(|id| id == guild_id), ..Default::default() }
}

pub fn check_emoji_availability_with_guild_fallback(
    emoji: &FlatEmoji,
    channel: Option<&Channel>,
    guild_id_fallback: Option<Id>,
) -> AvailabilityCheck {
    let Some(of_guild) = emoji.guild_id else { return AvailabilityCheck { can_use: true, ..Default::default() } };
    let here = channel.and_then(|channel| channel.guild_id).or(guild_id_fallback);
    let id = channel.map(|channel| channel.id);
    check_availability(of_guild, id, here, Permissions::USE_EXTERNAL_EMOJIS, |permission_label| {
        tr!(
            "You need the \"{permissionLabel}\" permission to use emoji from other communities here.",
            permissionLabel = permission_label
        )
    })
}

pub fn check_sticker_availability(sticker: &GuildSticker, channel: Option<&Channel>) -> AvailabilityCheck {
    let here = channel.and_then(|channel| channel.guild_id);
    let id = channel.map(|channel| channel.id);
    check_availability(sticker.guild_id, id, here, Permissions::USE_EXTERNAL_STICKERS, |permission_label| {
        tr!(
            "You need the \"{permissionLabel}\" permission to use stickers from other communities here.",
            permissionLabel = permission_label
        )
    })
}

pub fn filter_emojis_for_autocomplete(emojis: &[Rc<FlatEmoji>], channel: Option<&Channel>) -> Vec<Rc<FlatEmoji>> {
    emojis.iter().filter(|emoji| check_emoji_availability(emoji, channel).can_use).cloned().collect()
}

pub fn filter_stickers_for_autocomplete(
    stickers: &[Rc<GuildSticker>],
    channel: Option<&Channel>,
) -> Vec<Rc<GuildSticker>> {
    stickers.iter().filter(|sticker| check_sticker_availability(sticker, channel).can_use).cloned().collect()
}
