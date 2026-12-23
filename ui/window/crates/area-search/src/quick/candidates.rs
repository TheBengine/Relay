// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/state/QuickSwitcherCandidateBuilder.ts

use super::entry::{Entry, Target};
use base::constants::channel_constants::channel_types;
use base::{tr, Id, Str};
use rustc_hash::FxHashMap;
use state::runtime_config;
use state::channel::channel_utils::get_dm_display_name;
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_nickname};
use state::user::settings_utils::settings_constants::{get_settings_tabs, SettingsTab};
use state::user::settings_utils::settings_section_registry::{get_all_section_definitions, is_section_visible};
use state::{channel_threads, channels, favorites, guilds, read_states, thread_guilds, users, Channel, User};
use std::rc::Rc;

const UNREAD_SORT_WEIGHT_BOOST: f64 = 7.0 * 24.0 * 60.0 * 60.0 * 1000.0;

/// What is found by its number. Users without a direct message are made when they are found.
pub struct CandidateSets {
    pub users: FxHashMap<Id, Entry>,
    /// Direct messages by the channel's number.
    pub dms: FxHashMap<Id, Entry>,
    pub channels: FxHashMap<Id, Entry>,
    pub guilds: Vec<Entry>,
    pub virtual_guilds: Vec<Entry>,
    pub settings: Vec<Entry>,
}

/// A direct message nobody spoke in for long counts less, one with something unread more.
fn sort_weight(channel: &Channel) -> f64 {
    let recency = channel.last_message_id.unwrap_or(channel.id).timestamp();
    if read_states().is_unread_or_mentioned(channel.id) { recency + UNREAD_SORT_WEIGHT_BOOST } else { recency }
}

pub fn user_entry(user: Rc<User>, dm: Option<&Channel>) -> Entry {
    let title = dm.map_or_else(|| get_nickname(&user, None, None), get_dm_display_name);
    let subtitle = format_user_tag_for_streamer_mode(&user);
    Entry::new(user.id.to_string(), title, Some(subtitle), Target::User(user, dm.map(|channel| channel.id)))
}

fn guild_name(channel: &Channel) -> Option<Str> {
    Some(guilds().get_guild(channel.guild_id?)?.name.clone())
}

/// `buildChannelCandidate`; `None` for what cannot be gone to.
pub fn channel_entry(channel: &Rc<Channel>) -> Option<Entry> {
    let id = channel.id.to_string();
    let name = channel.name.clone().filter(|name| !name.is_empty());
    match channel.kind {
        channel_types::DM | channel_types::DM_PERSONAL_NOTES => {
            let me = users().current_user_id();
            let other = channel.recipient_ids.iter().find(|id| Some(**id) != me).or(channel.recipient_ids.first())?;
            Some(user_entry(users().get_user(*other)?, Some(channel)))
        }
        channel_types::GROUP_DM => {
            let names = channel.recipient_ids.iter().filter_map(|id| users().get_user(*id));
            let names: Vec<Str> = names.map(|user| get_nickname(&user, None, None)).filter(|name| !name.is_empty()).collect();
            let subtitle = if names.is_empty() { tr!("Group message") } else { names.join(", ").into() };
            Some(Entry::new(id, get_dm_display_name(channel), Some(subtitle), Target::GroupDm(channel.clone())))
        }
        channel_types::GUILD_TEXT | channel_types::GUILD_ANNOUNCEMENT => {
            channel.guild_id?;
            let title = name.unwrap_or_else(|| tr!("Unknown channel"));
            Some(Entry::new(id, title, guild_name(channel), Target::TextChannel(channel.clone())))
        }
        channel_types::GUILD_VOICE | channel_types::GUILD_STAGE_VOICE => {
            channel.guild_id?;
            let title = channel.name.clone().unwrap_or_else(|| tr!("Voice channel"));
            Some(Entry::new(id, title, guild_name(channel), Target::VoiceChannel(channel.clone())))
        }
        _ if channel.is_thread() || channel.is_thread_only() => {
            if !thread_guilds().is_active(channel.guild_id?) {
                return None;
            }
            if channel.is_thread() && channel_threads().get_thread(channel.id).is_none() {
                return None;
            }
            let parent = channel.parent_id.filter(|_| channel.is_thread()).and_then(|id| channels().get_channel(id));
            let parent = parent.and_then(|parent| parent.name.clone()).filter(|name| !name.is_empty());
            let guild = guild_name(channel);
            let subtitle = match parent {
                Some(parent) => Some(format!("{parent} · {}", guild.unwrap_or_default()).into()),
                None => guild,
            };
            let title = name.unwrap_or_else(|| tr!("Unknown channel"));
            Some(Entry::new(id, title, subtitle, Target::TextChannel(channel.clone())))
        }
        _ => None,
    }
}

fn settings_entries() -> Vec<Entry> {
    let tabs: Vec<SettingsTab> = get_settings_tabs();
    let entry = |tab: &SettingsTab| Entry::new(tab.kind, tab.label, None, Target::Settings(tab.clone(), None));
    let mut entries: Vec<Entry> = tabs.iter().map(entry).collect();
    for section in get_all_section_definitions().filter(|section| is_section_visible(section)) {
        let Some(tab) = tabs.iter().find(|tab| tab.kind == section.tab) else { continue };
        let target = Target::Settings(tab.clone(), Some(section.id));
        entries.push(Entry::new(format!("{}_{}", section.tab, section.id), section.label, Some(tab.label.into()), target));
    }
    entries
}

pub fn build_candidate_sets() -> CandidateSets {
    let direct_messages_disabled = runtime_config().direct_messages_disabled();
    let mut user_weights: FxHashMap<Id, f64> = FxHashMap::default();
    let mut found_users: FxHashMap<Id, Entry> = FxHashMap::default();
    let mut dms: FxHashMap<Id, Entry> = FxHashMap::default();
    let mut found_channels: FxHashMap<Id, Entry> = FxHashMap::default();
    for channel in channels().all_channels() {
        if direct_messages_disabled && channel.is_private() {
            continue;
        }
        let Some(entry) = channel_entry(&channel) else { continue };
        match &entry.target {
            // Two direct messages with one person: the livelier one.
            Target::User(user, _) => {
                let weight = sort_weight(&channel);
                if user_weights.get(&user.id).is_none_or(|known| *known < weight) {
                    user_weights.insert(user.id, weight);
                    found_users.insert(user.id, entry.clone());
                }
                let shown = found_users.get(&user.id).cloned().unwrap_or(entry);
                dms.insert(channel.id, shown);
            }
            Target::GroupDm(_) => {
                dms.insert(channel.id, entry);
            }
            _ => {
                found_channels.insert(channel.id, entry);
            }
        }
    }
    let guild = |guild: Rc<state::Guild>| Entry::new(guild.id.to_string(), guild.name.clone(), None, Target::Guild(guild));
    let mut virtual_guilds = Vec::new();
    if !direct_messages_disabled {
        virtual_guilds.push(Entry::new("home", tr!("Home"), Some(tr!("Direct messages")), Target::Home));
    }
    if favorites().has_any_favorites() {
        virtual_guilds.push(Entry::new("favorites", tr!("Favourites"), None, Target::Favorites));
    }
    CandidateSets {
        users: found_users,
        dms,
        channels: found_channels,
        guilds: guilds().get_guilds().into_iter().map(guild).collect(),
        virtual_guilds,
        settings: settings_entries(),
    }
}
