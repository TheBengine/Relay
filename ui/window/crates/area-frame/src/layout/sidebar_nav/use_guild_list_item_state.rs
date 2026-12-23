// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/UseGuildListItemState.ts, without stages.

use super::guild_list_item_props::GuildListItemProps;
use super::voice_badge::VoiceBadgeActivity;
use crate::awaiting::rail_items::{
    can_in_guild, combo_of_action, formatted_date_time, guild_counts, guild_is_unread, guild_mute,
    live_online_count, mention_count_for_guild, voice_states_in_guild, with_live_online_count, GuildCounts,
};
use crate::hooks::use_sidebar_voice_summary::{
    use_sidebar_voice_summary, SidebarVoiceRow, SidebarVoiceSummary, SidebarVoiceSummaryInput,
};
use state::user::locale_utils::get_formatting_locale as formatting_locale;
use base::perm::Permissions;
use base::tr;
use std::cmp::Ordering;
use ui::keybind_hint::keybind_utils::KeyCombo;
use view::Str;

pub struct GuildListItemState {
    pub has_unread_messages: bool,
    pub mention_count: u32,
    pub is_muted: bool,
    pub muted_text: Option<Str>,
    pub can_manage_guild: bool,
    pub voice_rows: Vec<SidebarVoiceRow>,
    pub has_voice_activity: bool,
    pub voice_badge_activity: Option<VoiceBadgeActivity>,
    pub guild_counts: Option<GuildCounts>,
    pub formatting_locale: Str,
    pub navigation_keybind: Option<KeyCombo>,
    pub guild_aria_label: Str,
}

/// The keys that go from the open community towards this one.
fn resolve_navigation_keybind(guild_index: Option<usize>, selected_guild_index: Option<usize>) -> Option<KeyCombo> {
    match guild_index?.cmp(&selected_guild_index?) {
        Ordering::Less => combo_of_action("nav_guild_prev"),
        Ordering::Greater => combo_of_action("nav_guild_next"),
        Ordering::Equal => None,
    }
}

fn resolve_muted_text(is_muted: bool, mute_end_time: Option<f64>) -> Option<Str> {
    match mute_end_time {
        _ if !is_muted => None,
        None => Some(tr!("Muted")),
        Some(end) if end <= js_sys::Date::now() => None,
        Some(end) => Some(tr!("Muted until {time}", time = formatted_date_time(end))),
    }
}

pub fn use_guild_list_item_state(row: &GuildListItemProps) -> GuildListItemState {
    let guild = &row.guild;
    let has_unread_messages = guild_is_unread(guild.id);
    let mention_count = mention_count_for_guild(guild.id);
    let (is_muted, mute_end_time) = guild_mute(guild.id);
    let SidebarVoiceSummary { voice_rows, has_voice_activity, badge_activity } =
        use_sidebar_voice_summary(&SidebarVoiceSummaryInput::Guild {
            guild: guild.id,
            voice_states: voice_states_in_guild(guild.id),
        });
    let mut parts = vec![guild.name.to_string()];
    let mut say = |part: Str| parts.push(part.to_string());
    if row.is_selected {
        say(tr!("selected"));
    }
    if mention_count > 0 {
        say(mention_count_aria(mention_count));
    } else if has_unread_messages {
        say(tr!("unread"));
    }
    if is_muted {
        say(tr!("muted"));
    }
    if guild.unavailable {
        say(tr!("temporarily unavailable"));
    }
    if has_voice_activity {
        say(tr!("voice activity"));
    }
    GuildListItemState {
        has_unread_messages,
        mention_count,
        is_muted,
        muted_text: resolve_muted_text(is_muted, mute_end_time),
        can_manage_guild: can_in_guild(Permissions::MANAGE_GUILD, guild),
        voice_rows,
        has_voice_activity,
        voice_badge_activity: badge_activity,
        guild_counts: guild_counts(guild.id).map(|counts| with_live_online_count(counts, live_online_count(guild.id))),
        formatting_locale: formatting_locale(),
        navigation_keybind: resolve_navigation_keybind(row.guild_index, row.selected_guild_index),
        guild_aria_label: parts.join(", ").into(),
    }
}

/// `MENTION_COUNT_ARIA_DESCRIPTOR`
pub fn mention_count_aria(mention_count: u32) -> Str {
    tr!("{mentionCount, plural, one {# mention} other {# mentions}}", mentionCount = mention_count)
}
