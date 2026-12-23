// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserGuildSettings.ts

use crate::channel::channel::Channel;
use crate::member::guild_members::later::after;
use crate::user::guild_settings_write_journal::journaled_guild_settings_writes;
use crate::user::unread_inbox_visibility::{resolve_unread_inbox_visibility, UnreadInboxVisibilityInput};
use crate::{advanced_settings, channels, guilds, initialization};
use base::constants::notification_constants::message_notifications;
use base::wire::{self, Field, GuildReady, MuteConfig};
use base::Id;
use host::log::Logger;
use rustc_hash::{FxHashMap, FxHashSet};
use rx::{Disposer, Obs, ObsMap};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use view::Timer;

static LOGGER: Logger = Logger::new("UserGuildSettings");

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelOverride {
    pub channel_id: Id,
    pub collapsed: bool,
    /// One of `MessageNotifications`.
    pub message_notifications: i64,
    pub muted: bool,
    pub mute_config: Option<MuteConfig>,
    pub unread_badges: Option<u32>,
    pub flags: Option<u32>,
}

impl ChannelOverride {
    /// `DEFAULT_CHANNEL_OVERRIDE`
    pub fn new(channel_id: Id) -> Self {
        Self {
            channel_id,
            collapsed: false,
            message_notifications: message_notifications::INHERIT,
            muted: false,
            mute_config: None,
            unread_badges: None,
            flags: None,
        }
    }

    pub fn with_updates(&self, updates: &wire::ChannelOverride) -> Self {
        Self {
            channel_id: self.channel_id,
            collapsed: updates.collapsed.or(self.collapsed),
            message_notifications: updates.message_notifications.or(self.message_notifications),
            muted: updates.muted.or(self.muted),
            mute_config: updates.mute_config.over(self.mute_config.clone()),
            unread_badges: updates.unread_badges.over(self.unread_badges),
            flags: updates.flags.over(self.flags),
        }
    }

    pub fn to_wire(&self) -> wire::ChannelOverride {
        wire::ChannelOverride {
            channel_id: Field::Is(self.channel_id),
            collapsed: Field::Is(self.collapsed),
            message_notifications: Field::Is(self.message_notifications),
            muted: Field::Is(self.muted),
            mute_config: self.mute_config.clone().into(),
            unread_badges: self.unread_badges.into(),
            flags: self.flags.map_or(Field::Absent, Field::Is),
        }
    }
}

pub type ChannelOverrides = BTreeMap<Id, ChannelOverride>;

#[derive(Clone, Debug, PartialEq)]
pub struct StoredGuildSettings {
    /// `@me` for direct messages.
    pub guild_id: Id,
    pub suppress_everyone: bool,
    pub suppress_roles: bool,
    pub mute_scheduled_events: bool,
    pub mobile_push: bool,
    pub muted: bool,
    pub message_notifications: i64,
    pub channel_overrides: Rc<ChannelOverrides>,
    pub mute_config: Option<MuteConfig>,
    pub version: i64,
    pub hide_muted_channels: bool,
    pub unread_badges: Option<u32>,
}

impl StoredGuildSettings {
    /// `getDefaultSettings`
    fn new(guild_id: Id) -> Self {
        let is_guild_context = guild_id != Id::ME && guild_id != Id::FAVORITES;
        Self {
            guild_id,
            suppress_everyone: false,
            suppress_roles: false,
            mute_scheduled_events: false,
            mobile_push: true,
            muted: false,
            message_notifications: if is_guild_context {
                message_notifications::INHERIT
            } else {
                message_notifications::ALL_MESSAGES
            },
            channel_overrides: Rc::default(),
            mute_config: None,
            version: -1,
            hide_muted_channels: false,
            unread_badges: None,
        }
    }

    fn with_updates(&self, updates: &wire::UserGuildSettings) -> Self {
        Self {
            guild_id: self.guild_id,
            suppress_everyone: updates.suppress_everyone.over(Some(self.suppress_everyone)).unwrap_or(false),
            suppress_roles: updates.suppress_roles.over(Some(self.suppress_roles)).unwrap_or(false),
            mute_scheduled_events: updates.mute_scheduled_events.over(Some(self.mute_scheduled_events)).unwrap_or(false),
            mobile_push: updates.mobile_push.over(Some(self.mobile_push)).unwrap_or(false),
            muted: updates.muted.over(Some(self.muted)).unwrap_or(false),
            message_notifications: updates
                .message_notifications
                .over(Some(self.message_notifications))
                .unwrap_or(message_notifications::NULL),
            channel_overrides: match &updates.channel_overrides {
                Field::Absent => self.channel_overrides.clone(),
                Field::Null => Rc::default(),
                Field::Is(given) => {
                    Rc::new(given.0.iter().map(|(id, one)| (*id, ChannelOverride::new(*id).with_updates(one))).collect())
                }
            },
            mute_config: updates.mute_config.over(self.mute_config.clone()),
            version: updates.version.or(self.version),
            hide_muted_channels: updates.hide_muted_channels.over(Some(self.hide_muted_channels)).unwrap_or(false),
            unread_badges: updates.unread_badges.over(self.unread_badges),
        }
    }

    /// `sanitizeGuildMute` and `sanitizeChannelMutes`: what has run out is no longer muted.
    fn sanitized(mut self) -> Self {
        let now = base::time::now();
        let is_over = |config: &Option<MuteConfig>| end_of(config).is_some_and(|end| end <= now);
        if self.muted && is_over(&self.mute_config) {
            self.muted = false;
            self.mute_config = None;
        }
        if self.channel_overrides.values().any(|one| one.muted && is_over(&one.mute_config)) {
            for one in Rc::make_mut(&mut self.channel_overrides).values_mut() {
                if one.muted && is_over(&one.mute_config) {
                    one.muted = false;
                    one.mute_config = None;
                }
            }
        }
        self
    }
}

/// `parseEndTime`; a date that could not be read arrives as 0.
fn end_of(config: &Option<MuteConfig>) -> Option<f64> {
    config.as_ref()?.end_time.value().map(|end| end.ms()).filter(|end| *end != 0.0)
}

fn is_explicit_notification_level(level: i64) -> bool {
    level != message_notifications::INHERIT && level != message_notifications::NULL
}

fn is_mute_active(muted: bool, config: &Option<MuteConfig>) -> bool {
    muted && end_of(config).is_none_or(|end| end > base::time::now())
}

/// Runs when a mute ends. As in a browser, a wait of more than 24 days wraps around.
fn at_end_of(config: &Option<MuteConfig>, run: impl FnOnce() + 'static) -> Option<Timer> {
    let delay = end_of(config)? - base::time::now();
    if delay > 0.0 {
        after(delay as i64 as i32, run)
    } else {
        None
    }
}

#[derive(Default)]
pub struct UserGuildSettingsStore {
    guild_settings: ObsMap<Id, Rc<StoredGuildSettings>>,
    update_counter: Obs<u32>,
    pending_guild_updates: RefCell<Vec<Option<Id>>>,
    /// Of the community itself (`None`) and of its channels.
    mute_timers: RefCell<FxHashMap<Id, Vec<Timer>>>,
}

rx::store!(pub fn user_guild_settings() -> UserGuildSettingsStore = UserGuildSettingsStore::default(););

/// In all methods `None` in place of a community means direct messages.
impl UserGuildSettingsStore {
    pub fn version(&self) -> u32 {
        self.update_counter.get()
    }

    fn notify_change(&self, guild_id: Option<Id>) {
        {
            let mut pending = self.pending_guild_updates.borrow_mut();
            if !pending.contains(&guild_id) {
                pending.push(guild_id);
            }
        }
        self.update_counter.update(|counter| *counter = counter.wrapping_add(1));
    }

    fn ensure_guild_settings(&self, key: Id) -> Rc<StoredGuildSettings> {
        self.guild_settings.get(&key).unwrap_or_else(|| {
            let settings = Rc::new(StoredGuildSettings::new(key));
            self.guild_settings.insert_always(key, settings.clone());
            settings
        })
    }

    pub fn get_guild_settings(&self, guild_id: Option<Id>) -> Rc<StoredGuildSettings> {
        let key = guild_id.unwrap_or(Id::ME);
        self.guild_settings.get(&key).unwrap_or_else(|| Rc::new(StoredGuildSettings::new(key)))
    }

    pub fn get_settings_for_scope(&self, guild_id: Option<Id>) -> Rc<StoredGuildSettings> {
        self.get_guild_settings(guild_id)
    }

    fn setup_mute_timers(&self, key: Id, settings: &StoredGuildSettings) {
        self.mute_timers.borrow_mut().remove(&key);
        let mut timers = Vec::new();
        if settings.muted {
            timers.extend(at_end_of(&settings.mute_config, move || {
                let unmuted = wire::UserGuildSettings { muted: Field::Is(false), mute_config: Field::Null, ..Default::default() };
                user_guild_settings().update_guild_settings(Some(key), &unmuted);
                LOGGER.debug(format!("Guild mute of {key} expired"));
            }));
        }
        for one in settings.channel_overrides.values().filter(|one| one.muted) {
            let channel_id = one.channel_id;
            timers.extend(at_end_of(&one.mute_config, move || {
                let unmuted = wire::ChannelOverride { muted: Field::Is(false), mute_config: Field::Null, ..Default::default() };
                user_guild_settings().update_channel_override(Some(key), channel_id, &unmuted);
                LOGGER.debug(format!("Channel mute of {channel_id} expired"));
            }));
        }
        if !timers.is_empty() {
            self.mute_timers.borrow_mut().insert(key, timers);
        }
    }

    fn store(&self, guild_id: Option<Id>, settings: StoredGuildSettings) {
        let key = settings.guild_id;
        self.setup_mute_timers(key, &settings);
        self.guild_settings.insert_always(key, Rc::new(settings));
        self.notify_change(guild_id);
    }

    pub fn update_guild_settings(&self, guild_id: Option<Id>, updates: &wire::UserGuildSettings) {
        rx::batch(|| {
            let existing = self.ensure_guild_settings(guild_id.unwrap_or(Id::ME));
            let sanitized = existing.with_updates(updates).sanitized();
            if *existing != sanitized {
                self.store(guild_id, sanitized);
            }
        });
    }

    pub fn update_channel_override(&self, guild_id: Option<Id>, channel_id: Id, updates: &wire::ChannelOverride) {
        rx::batch(|| {
            let mut next = (*self.ensure_guild_settings(guild_id.unwrap_or(Id::ME))).clone();
            let overrides = Rc::make_mut(&mut next.channel_overrides);
            let updated = overrides.get(&channel_id).cloned().unwrap_or_else(|| ChannelOverride::new(channel_id)).with_updates(updates);
            overrides.insert(channel_id, updated);
            self.store(guild_id, next.sanitized());
        });
    }

    pub fn is_everyone_mention_suppressed(&self, guild_id: Option<Id>) -> bool {
        guild_id.is_some() && self.get_guild_settings(guild_id).suppress_everyone
    }

    pub fn is_role_mention_suppressed(&self, guild_id: Option<Id>) -> bool {
        guild_id.is_some() && self.get_guild_settings(guild_id).suppress_roles
    }

    pub fn is_whole_guild_muted(&self, guild_id: Option<Id>) -> bool {
        let settings = self.get_guild_settings(guild_id);
        is_mute_active(settings.muted, &settings.mute_config)
    }

    pub fn get_guild_message_notifications(&self, guild_id: Option<Id>) -> i64 {
        let level = self.get_guild_settings(guild_id).message_notifications;
        if is_explicit_notification_level(level) {
            return level;
        }
        guild_id
            .and_then(|id| guilds().get_guild(id))
            .map_or(message_notifications::ALL_MESSAGES, |guild| guild.effective_message_notifications())
    }

    pub fn get_channel_override(&self, guild_id: Option<Id>, channel_id: Id) -> Option<ChannelOverride> {
        self.get_guild_settings(guild_id).channel_overrides.get(&channel_id).cloned()
    }

    pub fn get_channel_notification_level(&self, guild_id: Option<Id>, channel_id: Id) -> i64 {
        self.get_channel_override(guild_id, channel_id).map_or(message_notifications::NULL, |one| one.message_notifications)
    }

    pub fn is_channel_directly_muted(&self, guild_id: Option<Id>, channel_id: Id) -> bool {
        self.get_channel_override(guild_id, channel_id).is_some_and(|one| is_mute_active(one.muted, &one.mute_config))
    }

    pub fn is_parent_category_muted(&self, guild_id: Option<Id>, channel_id: Id) -> bool {
        guild_id.is_some()
            && channels()
                .get_channel(channel_id)
                .and_then(|channel| channel.parent_id)
                .is_some_and(|parent| self.is_channel_directly_muted(guild_id, parent))
    }

    pub fn is_muted_at_any_level(&self, guild_id: Option<Id>, channel_id: Id) -> bool {
        self.is_whole_guild_muted(guild_id)
            || self.is_parent_category_muted(guild_id, channel_id)
            || self.is_channel_directly_muted(guild_id, channel_id)
    }

    pub fn is_guild_or_channel_muted(&self, guild_id: Option<Id>, channel_id: Id) -> bool {
        self.is_whole_guild_muted(guild_id) || self.is_channel_directly_muted(guild_id, channel_id)
    }

    pub fn is_category_or_channel_muted(&self, guild_id: Option<Id>, channel_id: Id) -> bool {
        self.is_parent_category_muted(guild_id, channel_id) || self.is_channel_directly_muted(guild_id, channel_id)
    }

    pub fn is_channel_section_collapsed(&self, guild_id: Option<Id>, channel_id: Id) -> bool {
        self.get_channel_override(guild_id, channel_id).is_some_and(|one| one.collapsed)
    }

    pub fn resolve_effective_message_notifications(&self, channel: &Channel) -> i64 {
        let guild_id = channel.guild_id;
        let direct = self.get_channel_notification_level(guild_id, channel.id);
        if is_explicit_notification_level(direct) {
            return direct;
        }
        if let (Some(parent), Some(_)) = (channel.parent_id, guild_id) {
            let level = self.get_channel_notification_level(guild_id, parent);
            if is_explicit_notification_level(level) {
                return level;
            }
        }
        self.get_guild_message_notifications(guild_id)
    }

    pub fn get_channel_unread_badges_level(&self, guild_id: Option<Id>, channel_id: Id) -> Option<i64> {
        if !advanced_settings().unread_badge_customization_enabled() {
            return None;
        }
        self.get_channel_override(guild_id, channel_id)?.unread_badges.map(i64::from)
    }

    pub fn get_guild_unread_badges_level(&self, guild_id: Option<Id>) -> Option<i64> {
        if !advanced_settings().unread_badge_customization_enabled() {
            return None;
        }
        self.get_guild_settings(guild_id).unread_badges.map(i64::from)
    }

    fn get_locked_community_unread_badges_level(&self, guild_id: Option<Id>) -> Option<i64> {
        guild_id?;
        if self.is_whole_guild_muted(guild_id) {
            return Some(message_notifications::NO_MESSAGES);
        }
        let level = self.get_guild_message_notifications(guild_id);
        (level == message_notifications::ALL_MESSAGES || level == message_notifications::NO_MESSAGES).then_some(level)
    }

    pub fn resolved_unread_badges_level(&self, channel: &Channel) -> Option<i64> {
        let guild_id = channel.guild_id;
        let explicit = |level: Option<i64>| level.filter(|level| is_explicit_notification_level(*level));
        explicit(self.get_channel_unread_badges_level(guild_id, channel.id))
            .or_else(|| {
                guild_id?;
                explicit(self.get_channel_unread_badges_level(guild_id, channel.parent_id?))
            })
            .or_else(|| explicit(self.get_guild_unread_badges_level(guild_id)))
    }

    pub fn resolved_guild_unread_badges_level(&self, channel: &Channel) -> Option<i64> {
        self.get_locked_community_unread_badges_level(channel.guild_id).or_else(|| self.resolved_unread_badges_level(channel))
    }

    pub fn should_show_channel_in_unread_inbox(&self, channel: &Channel, has_unread: bool, has_mentions: bool) -> bool {
        resolve_unread_inbox_visibility(UnreadInboxVisibilityInput {
            unread_badges_level: self.resolved_unread_badges_level(channel),
            is_muted: self.is_muted_at_any_level(channel.guild_id, channel.id),
            has_unread,
            has_mentions,
        })
    }

    pub fn handle_gateway_ready(&self, user_guild_settings: &[wire::UserGuildSettings]) {
        rx::batch(|| {
            let incoming: FxHashSet<Id> = if rx::untracked(|| initialization().is_stale()) {
                user_guild_settings.iter().map(|settings| settings.guild_id.or(Id::ME)).collect()
            } else {
                self.mute_timers.borrow_mut().clear();
                self.guild_settings.clear();
                FxHashSet::default()
            };
            for id in self.guild_settings.keys() {
                if !incoming.contains(&id) {
                    self.mute_timers.borrow_mut().remove(&id);
                    self.guild_settings.remove(&id);
                    self.notify_change(Some(id));
                }
            }
            for settings in user_guild_settings {
                self.update_guild_settings(settings.guild_id.cloned(), settings);
            }
        });
    }

    pub fn hydrate_from_snapshot(&self, user_guild_settings: &[wire::UserGuildSettings]) {
        rx::batch(|| {
            self.handle_gateway_ready(user_guild_settings);
            for (key, updates) in journaled_guild_settings_writes() {
                self.update_guild_settings(Some(key).filter(|key| *key != Id::ME), &updates);
            }
        });
    }

    pub fn handle_user_guild_settings_update(&self, data: &wire::UserGuildSettings) {
        self.update_guild_settings(data.guild_id.cloned(), data);
    }

    pub fn handle_guild_create(&self, data: &GuildReady) {
        rx::batch(|| {
            self.ensure_guild_settings(data.id);
            self.notify_change(Some(data.id));
        });
    }

    pub fn consume_pending_guild_updates(&self) -> Vec<Option<Id>> {
        self.pending_guild_updates.take()
    }

    /// Calls at once and then after every change.
    pub fn subscribe(&self, callback: impl Fn() + 'static) -> Disposer {
        let callback = Rc::new(callback);
        let later = callback.clone();
        let subscription = rx::reaction(|| user_guild_settings().version(), move |_, _| later());
        rx::untracked(|| callback());
        subscription
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire::When;

    #[test]
    fn merges_mutes_and_levels() {
        let store = user_guild_settings();
        let guild = Some(Id(7));
        let at = |ms: f64| Field::Is(MuteConfig { end_time: Field::Is(When::from_ms(base::time::now() + ms)), ..Default::default() });
        let settings: wire::UserGuildSettings = serde_json::from_value(serde_json::json!({
            "guild_id": "7", "suppress_roles": true, "message_notifications": 1,
            "channel_overrides": [{"channel_id": "70", "muted": true}, {"channel_id": "71", "message_notifications": 2, "collapsed": true}],
        }))
        .unwrap();
        store.handle_user_guild_settings_update(&settings);
        let version = store.version();
        store.handle_user_guild_settings_update(&settings);
        assert_eq!(store.version(), version, "nothing new, nothing told");
        assert!(store.is_channel_directly_muted(guild, Id(70)) && store.is_role_mention_suppressed(guild));
        assert!(!store.is_everyone_mention_suppressed(guild) && store.is_channel_section_collapsed(guild, Id(71)));

        store.update_channel_override(guild, Id(70), &wire::ChannelOverride { mute_config: at(60_000.0), ..Default::default() });
        assert!(store.is_muted_at_any_level(guild, Id(70)));
        store.update_channel_override(guild, Id(70), &wire::ChannelOverride { mute_config: at(-1.0), ..Default::default() });
        let over = store.get_channel_override(guild, Id(70)).unwrap();
        assert!(!over.muted && over.mute_config.is_none(), "a mute that has run out is taken away");

        let channel = |id: u64, parent: Option<u64>| {
            let text = serde_json::json!({"id": id.to_string(), "type": 0, "guild_id": "7", "parent_id": parent.map(|id| id.to_string())});
            Channel::new(&serde_json::from_value(text).unwrap())
        };
        assert_eq!(store.resolve_effective_message_notifications(&channel(71, None)), 2);
        assert_eq!(store.resolve_effective_message_notifications(&channel(72, Some(71))), 2);
        assert_eq!(store.resolve_effective_message_notifications(&channel(72, Some(70))), 1);
        assert_eq!(store.get_guild_settings(Some(Id(8))).message_notifications, message_notifications::INHERIT);
        assert_eq!(store.get_guild_message_notifications(None), message_notifications::ALL_MESSAGES);
        assert_eq!(store.consume_pending_guild_updates(), [guild]);

        store.update_guild_settings(guild, &wire::UserGuildSettings { channel_overrides: Field::Null, ..Default::default() });
        assert!(store.get_guild_settings(guild).channel_overrides.is_empty() && store.get_guild_settings(guild).suppress_roles);
    }
}
