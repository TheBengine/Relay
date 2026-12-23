// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserSettings.ts
// The preferences that are synced as one message, and how they are sent: user_settings/sync.rs.

mod sync;

use super::custom_status::{from_gateway_custom_status, to_api_custom_status_payload, to_gateway_custom_status, CustomStatus};
use crate::presence::local_presence::local_presence;
use base::constants::status_constants::status_types;
use base::constants::user_constants::{render_spoilers, sticker_animation_options, DEFAULT_GUILD_FOLDER_ICON};
use base::wire::{self, Field, When};
use base::{Id, Str};
use host::http;
use host::log::Logger;
use host::synced::SyncedPreferences;
use rx::Obs;
use std::cell::RefCell;
use std::future::Future;
use std::rc::Rc;

static LOGGER: Logger = Logger::new("UserSettings");
const USER_SETTINGS: &str = "/users/@me/settings";
const PRIVACY_SETUP_VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuildFolder {
    pub id: Option<i64>,
    pub name: Option<Str>,
    pub color: Option<u32>,
    pub flags: u32,
    pub icon: Str,
    pub guild_ids: Vec<Id>,
}

impl From<&wire::GuildFolder> for GuildFolder {
    fn from(folder: &wire::GuildFolder) -> Self {
        Self {
            id: folder.id.cloned(),
            name: folder.name.cloned(),
            color: folder.color.cloned(),
            flags: folder.flags.or(0),
            icon: folder.icon.or(DEFAULT_GUILD_FOLDER_ICON.into()),
            guild_ids: folder.guild_ids.clone(),
        }
    }
}
impl From<&GuildFolder> for wire::GuildFolder {
    fn from(folder: &GuildFolder) -> Self {
        Self {
            id: folder.id.into(),
            name: folder.name.clone().into(),
            color: folder.color.into(),
            flags: Field::Is(folder.flags),
            icon: Field::Is(folder.icon.clone()),
            guild_ids: folder.guild_ids.clone(),
        }
    }
}

/// The settings that are kept as the server sends them; each has a method of its name.
macro_rules! plain_settings {
    ($($name:ident: $ty:ty = $default:expr;)*) => {
        pub struct UserSettingsStore {
            $($name: Obs<$ty>,)*
            status: Obs<Str>,
            status_resets_at: Obs<Option<f64>>,
            status_resets_to: Obs<Option<Str>>,
            regional_format: Obs<Option<Str>>,
            privacy_setup_version: Obs<Option<u32>>,
            restricted_guilds: Obs<Rc<[Id]>>,
            bot_restricted_guilds: Obs<Rc<[Id]>>,
            staff_dm_access_user_ids: Obs<Rc<[Id]>>,
            trusted_domains: Obs<Rc<[Str]>>,
            guild_folders: Obs<Rc<[GuildFolder]>>,
            custom_status: Obs<Option<CustomStatus>>,
            synced_preferences: Obs<Rc<SyncedPreferences>>,
            hydrated: Obs<bool>,
            awaiting_account_settings: Obs<bool>,
            account_epoch: Obs<u32>,
            sync: RefCell<sync::Sync>,
        }
        impl Default for UserSettingsStore {
            fn default() -> Self {
                Self {
                    $($name: Obs::new($default),)*
                    status: Obs::new(status_types::ONLINE.into()),
                    status_resets_at: Obs::default(),
                    status_resets_to: Obs::default(),
                    regional_format: Obs::default(),
                    privacy_setup_version: Obs::default(),
                    restricted_guilds: Obs::new(Rc::new([])),
                    bot_restricted_guilds: Obs::new(Rc::new([])),
                    staff_dm_access_user_ids: Obs::new(Rc::new([])),
                    trusted_domains: Obs::new(Rc::new([])),
                    guild_folders: Obs::new(Rc::new([])),
                    custom_status: Obs::default(),
                    synced_preferences: Obs::default(),
                    hydrated: Obs::default(),
                    awaiting_account_settings: Obs::default(),
                    account_epoch: Obs::default(),
                    sync: RefCell::default(),
                }
            }
        }
        impl UserSettingsStore {
            $(pub fn $name(&self) -> $ty {
                self.$name.get()
            })*
            fn take_plain(&self, from: &wire::UserSettings) {
                $(if let Some(value) = from.$name.value() {
                    self.$name.set(value.clone());
                })*
            }
            fn put_plain(&self, into: &mut wire::UserSettings) {
                $(into.$name = Field::Is(self.$name.get_untracked());)*
            }
        }
    };
}
plain_settings! {
    theme: Str = "dark".into();
    time_format: u32 = 0;
    timestamp_format: u32 = 0;
    locale: Str = "en-US".into();
    default_guilds_restricted: bool = false;
    bot_default_guilds_restricted: bool = false;
    inline_attachment_media: bool = true;
    inline_embed_media: bool = true;
    gif_auto_play: bool = true;
    render_embeds: bool = true;
    render_reactions: bool = true;
    animate_emoji: bool = true;
    animate_stickers: u32 = sticker_animation_options::ALWAYS_ANIMATE;
    render_spoilers: u32 = render_spoilers::ON_CLICK;
    message_display_compact: bool = false;
    developer_mode: bool = false;
    friend_source_flags: u32 = 0;
    incoming_call_flags: u32 = 0;
    group_dm_add_permission_flags: u32 = 0;
    profile_privacy: u32 = 0;
    default_share_voice_activity: bool = true;
    afk_timeout: u32 = 600;
    default_hide_muted_channels: bool = false;
    sensitive_content_friend_dm_filter: u32 = 0;
    sensitive_content_non_friend_dm_filter: u32 = 0;
    sensitive_content_guild_filter: u32 = 0;
    allow_mature_content_on_ios: bool = false;
}

rx::store!(pub fn user_settings() -> UserSettingsStore = UserSettingsStore::default(););

/// `StatusConstants.normalizeStatus`.
pub fn normalize_status(value: Option<&str>) -> Str {
    let known = status_types::ENTRIES.iter().find(|(_, status)| Some(*status) == value);
    known.map_or(status_types::OFFLINE, |(_, status)| status).into()
}

/// `settings` with every key that `patch` has, taken from `values`.
fn overlay(settings: &mut wire::UserSettings, patch: &wire::UserSettings, values: &wire::UserSettings) {
    macro_rules! each {
        ($($key:ident)*) => {$(
            if patch.$key.is_present() {
                settings.$key = values.$key.clone();
            }
        )*};
    }
    each! {
        status status_resets_at status_resets_to theme locale regional_format restricted_guilds bot_restricted_guilds
        default_guilds_restricted bot_default_guilds_restricted inline_attachment_media inline_embed_media gif_auto_play
        render_embeds render_reactions animate_emoji animate_stickers render_spoilers message_display_compact
        friend_source_flags incoming_call_flags group_dm_add_permission_flags guild_folders custom_status afk_timeout
        time_format timestamp_format developer_mode trusted_domains default_hide_muted_channels
        sensitive_content_friend_dm_filter sensitive_content_non_friend_dm_filter sensitive_content_guild_filter
        allow_mature_content_on_ios staff_dm_access_user_ids profile_privacy default_share_voice_activity privacy_setup_version
    }
}

/// What the user set about motion, for one kind of moving picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimatedMediaKind {
    Emoji,
    Gif,
    Sticker,
}

/// Of `MotionPreferencesMachine.ts`: `None` when nothing has to be calmed down.
fn calm(kind: AnimatedMediaKind) -> bool {
    if !ui::accessibility::accessibility().use_reduced_motion() {
        return false;
    }
    let keep = &crate::slots::KEEP_UNDER_REDUCED_MOTION;
    !(keep.is_filled() && keep.call(kind))
}

impl UserSettingsStore {
    pub fn status(&self) -> Str {
        self.status.get()
    }
    pub fn status_resets_at(&self) -> Option<f64> {
        self.status_resets_at.get()
    }
    pub fn status_resets_to(&self) -> Option<Str> {
        self.status_resets_to.get()
    }
    pub fn regional_format(&self) -> Option<Str> {
        self.regional_format.get()
    }
    pub fn privacy_setup_version(&self) -> Option<u32> {
        self.privacy_setup_version.get()
    }
    pub fn restricted_guilds(&self) -> Rc<[Id]> {
        self.restricted_guilds.get()
    }
    pub fn bot_restricted_guilds(&self) -> Rc<[Id]> {
        self.bot_restricted_guilds.get()
    }
    pub fn staff_dm_access_user_ids(&self) -> Rc<[Id]> {
        self.staff_dm_access_user_ids.get()
    }
    pub fn trusted_domains(&self) -> Rc<[Str]> {
        self.trusted_domains.get()
    }
    pub fn guild_folders(&self) -> Rc<[GuildFolder]> {
        self.guild_folders.get()
    }
    pub fn custom_status(&self) -> Option<CustomStatus> {
        self.custom_status.get()
    }
    pub fn synced_preferences(&self) -> Rc<SyncedPreferences> {
        self.synced_preferences.get()
    }

    pub fn get_status_resets_at(&self) -> Option<f64> {
        self.status_resets_at.get()
    }
    pub fn get_status_resets_to(&self) -> Option<Str> {
        self.status_resets_to.get()
    }
    pub fn apply_local_locale(&self, locale: &str) {
        self.locale.set(apply_locale_change(locale));
    }

    pub fn get_gif_auto_play(&self) -> bool {
        self.gif_auto_play.get() && !calm(AnimatedMediaKind::Gif)
    }
    pub fn get_animate_emoji(&self) -> bool {
        self.animate_emoji.get() && !calm(AnimatedMediaKind::Emoji)
    }
    pub fn get_animate_stickers(&self) -> u32 {
        let base = self.animate_stickers.get();
        if base == sticker_animation_options::ALWAYS_ANIMATE && calm(AnimatedMediaKind::Sticker) {
            return sticker_animation_options::ANIMATE_ON_INTERACTION;
        }
        base
    }
    pub fn get_message_display_compact(&self) -> bool {
        self.message_display_compact.get()
    }

    pub fn is_privacy_setup_pending(&self) -> bool {
        !self.awaiting_account_settings.get()
            && self.privacy_setup_version.get().is_some_and(|version| version < PRIVACY_SETUP_VERSION)
            && !direct_messages_disabled()
    }
    pub fn get_custom_status(&self) -> Option<CustomStatus> {
        self.custom_status.get()
    }
    pub fn get_afk_timeout(&self) -> u32 {
        self.afk_timeout.get()
    }
    pub fn trust_all_domains(&self) -> bool {
        self.trusted_domains.with(|domains| domains.iter().any(|domain| domain == "*"))
    }
    pub fn is_hydrated(&self) -> bool {
        self.hydrated.get()
    }
    pub fn get_account_epoch(&self) -> u32 {
        self.account_epoch.get()
    }
    pub fn mark_session_changing(&self) {
        self.hydrated.set(false);
    }

    /// Another account signs in: nothing of the old one stays.
    pub fn handle_account_transition(&'static self) {
        rx::batch(|| {
            self.account_epoch.set(self.account_epoch.get_untracked() + 1);
            self.hydrated.set(false);
            self.awaiting_account_settings.set(true);
            self.status.set(status_types::ONLINE.into());
            self.status_resets_at.set(None);
            self.status_resets_to.set(None);
            self.custom_status.set(None);
            self.guild_folders.set(Rc::new([]));
            self.restricted_guilds.set(Rc::new([]));
            self.bot_restricted_guilds.set(Rc::new([]));
            self.staff_dm_access_user_ids.set(Rc::new([]));
            self.trusted_domains.set(Rc::new([]));
            self.forget_synced_preferences();
        });
    }

    pub fn handle_gateway_ready(&'static self, user_settings: &wire::UserSettings) {
        self.update_user_settings(user_settings, true);
    }

    /// `hydrate`: it comes from the server, not from here.
    pub fn update_user_settings(&'static self, settings: &wire::UserSettings, hydrate: bool) {
        rx::batch(|| rx::untracked(|| self.take(settings, hydrate)));
    }

    fn take(&'static self, settings: &wire::UserSettings, hydrate: bool) {
        let shown = || (self.status.get(), self.custom_status.get(), self.afk_timeout.get());
        let (before, was_hydrated) = (shown(), self.hydrated.get());
        if hydrate {
            self.hydrated.set(true);
            self.awaiting_account_settings.set(false);
        }
        let old_locale = self.locale.get();
        self.take_plain(settings);
        self.status.set(normalize_status(settings.status.value().map(|status| &**status)));
        self.status_resets_at.set(settings.status_resets_at.value().map(|at| at.ms()));
        self.status_resets_to.set(settings.status_resets_to.cloned());
        if let Some(theme) = settings.theme.value() {
            let slot = &crate::slots::SERVER_THEME;
            if slot.is_filled() {
                slot.call(theme.clone());
            }
        }
        self.timestamp_format.set(settings.timestamp_format.or(0));
        self.regional_format.set(settings.regional_format.cloned());
        self.locale.set(apply_locale_change(&settings.locale.or(old_locale)));
        fn list<T: Clone + PartialEq + 'static>(into: &Obs<Rc<[T]>>, from: &Field<Vec<T>>) {
            if let Some(list) = from.value() {
                into.set(list.as_slice().into());
            }
        }
        list(&self.restricted_guilds, &settings.restricted_guilds);
        list(&self.bot_restricted_guilds, &settings.bot_restricted_guilds);
        list(&self.trusted_domains, &settings.trusted_domains);
        if settings.staff_dm_access_user_ids.is_present() {
            self.staff_dm_access_user_ids.set(settings.staff_dm_access_user_ids.or(Vec::new()).into());
        }
        sync::write("debugLoggingEnabled", Some(self.developer_mode.get().to_string()));
        self.privacy_setup_version.set(settings.privacy_setup_version.cloned());
        if let Some(folders) = settings.guild_folders.value() {
            self.guild_folders.set(folders.iter().map(GuildFolder::from).collect());
        }
        self.custom_status.set(from_gateway_custom_status(settings.custom_status.value()));
        if settings.synced_preferences.is_present() {
            self.take_synced_preferences(&settings.synced_preferences.or(Str::default()));
        }
        if shown() != before {
            local_presence().update_presence();
        }
        if hydrate && !was_hydrated {
            local_presence().update_presence();
            self.flush_what_is_dirty();
        }
    }

    /// Everything but the synced preferences, as the server would send it.
    fn snapshot(&self) -> wire::UserSettings {
        let mut all = wire::UserSettings {
            status: Field::Is(self.status.get_untracked()),
            status_resets_at: self.status_resets_at.get_untracked().map(When::from_ms).into(),
            status_resets_to: self.status_resets_to.get_untracked().into(),
            regional_format: self.regional_format.get_untracked().into(),
            restricted_guilds: Field::Is(self.restricted_guilds.get_untracked().to_vec()),
            bot_restricted_guilds: Field::Is(self.bot_restricted_guilds.get_untracked().to_vec()),
            staff_dm_access_user_ids: Field::Is(self.staff_dm_access_user_ids.get_untracked().to_vec()),
            trusted_domains: Field::Is(self.trusted_domains.get_untracked().to_vec()),
            guild_folders: Field::Is(self.guild_folders.get_untracked().iter().map(wire::GuildFolder::from).collect()),
            custom_status: to_gateway_custom_status(self.custom_status.get_untracked().as_ref()).into(),
            privacy_setup_version: self.privacy_setup_version.get_untracked().into(),
            ..Default::default()
        };
        self.put_plain(&mut all);
        all
    }

    /// Tells when one of the settings changes that decide how messages look, and at once.
    pub fn subscribe(&'static self, callback: impl Fn() + 'static) -> rx::Disposer {
        let seen = move || {
            (
                (self.inline_attachment_media.get(), self.inline_embed_media.get(), self.gif_auto_play.get()),
                (self.render_embeds.get(), self.render_reactions.get(), self.animate_emoji.get()),
                (self.animate_stickers.get(), self.render_spoilers.get(), self.message_display_compact.get()),
            )
        };
        rx::untracked(&callback);
        rx::reaction(seen, move |_, _| callback())
    }

    /// Shows `settings` (the keys that are there) at once, sends them, and puts back what was when the server refuses.
    pub fn save_settings(&'static self, settings: wire::UserSettings) -> impl Future<Output = Result<(), http::Error>> {
        let previous = self.snapshot();
        let mut payload = settings.clone();
        if settings.custom_status.is_present() {
            let status = from_gateway_custom_status(settings.custom_status.value());
            payload.custom_status = to_api_custom_status_payload(status.as_ref()).into();
        }
        let mut merged = previous.clone();
        overlay(&mut merged, &settings, &settings);
        self.update_user_settings(&merged, false);
        let sent = http::patch(USER_SETTINGS).json(&payload).done();
        async move {
            let answer = sent.await;
            if let Err(error) = &answer {
                LOGGER.error(format!("Failed to update user settings: {error:?}"));
                self.revert(&settings, &previous);
            }
            answer
        }
    }

    fn revert(&'static self, settings: &wire::UserSettings, previous: &wire::UserSettings) {
        let mut reverted = self.snapshot();
        overlay(&mut reverted, settings, previous);
        self.update_user_settings(&reverted, false);
    }
}

/// The window speaks English; the language still decides how dates look and is shared with the present window.
fn apply_locale_change(locale: &str) -> Str {
    let locale = if locale.is_empty() { "en-US" } else { locale };
    sync::write("fluxer:i18n:chosen-locale", Some(locale.to_owned()));
    locale.to_owned().into()
}

fn direct_messages_disabled() -> bool {
    false
}

pub fn start() {
    user_settings().begin_sync();
    host::synced::set_synced_field_user_settings(user_settings());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from_server() -> wire::UserSettings {
        let events: serde_json::Value = serde_json::from_str(include_str!("../../../base/fixtures/start.json")).unwrap();
        serde_json::from_value(events["events"][0]["d"]["user_settings"].clone()).unwrap()
    }

    #[test]
    fn takes_what_the_server_sends() {
        let settings = user_settings();
        settings.handle_gateway_ready(&from_server());
        assert!(settings.is_hydrated());
        assert_eq!((settings.locale().as_str(), settings.friend_source_flags(), settings.sensitive_content_guild_filter()), ("en-GB", 7, 1));
        assert!(!settings.default_share_voice_activity());
        assert_eq!(settings.guild_folders()[0].id, Some(-1));
        assert_eq!(settings.privacy_setup_version(), Some(1));
        assert!(!settings.is_privacy_setup_pending());
    }

    #[test]
    fn a_change_is_seen_at_once_and_taken_back() {
        let settings = user_settings();
        settings.handle_gateway_ready(&from_server());
        let patch = wire::UserSettings { render_spoilers: Field::Is(2), status: Field::Is("dnd".into()), ..Default::default() };
        assert_eq!(serde_json::to_string(&patch).unwrap(), r#"{"status":"dnd","render_spoilers":2}"#);
        let previous = settings.snapshot();
        drop(settings.save_settings(patch.clone()));
        assert_eq!((settings.render_spoilers(), settings.status().as_str()), (2, "dnd"));
        settings.afk_timeout.set(60);
        settings.revert(&patch, &previous);
        assert_eq!((settings.render_spoilers(), settings.status().as_str(), settings.afk_timeout()), (1, "online", 60));
    }

    #[test]
    fn an_unknown_status_is_offline() {
        assert_eq!((normalize_status(Some("idle")).as_str(), normalize_status(Some("x")).as_str(), normalize_status(None).as_str()), ("idle", "offline", "offline"));
    }
}
