// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/GuildNotificationSettingsModal.tsx and
// channel/components/ChannelOptionLabel.tsx

//! What a community tells of. Notifications to phones are left out, as in Relay today.

use super::notification_override_item::NotificationOverrideItem;
use base::constants::channel_constants::channel_types::GUILD_CATEGORY;
use base::constants::notification_constants::message_notifications::{ALL_MESSAGES, INHERIT, NO_MESSAGES, ONLY_MENTIONS};
use base::constants::user_constants::mention_reply_preferences as preferences;
use base::{texts, tr, wire, Id};
use css::{ChannelOptionLabel, GuildNotificationSettingsModal as styles};
use state::app::i18n_display_constants::{EVERYONE_MENTION, HERE_MENTION};
use state::member::guild_member_commands::{self, GuildProfilePatch};
use state::slots::{self, CHANNEL_ICON};
use state::user::user_guild_settings_commands::{self as commands, update_channel_override};
use state::{advanced_settings, channels, guild_members, guilds, user_guild_settings, users};
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::modal_commands;
use ui::components::form::Switch;
use ui::dialogs::{modal, ModalSize};
use ui::radio_group::{RadioGroup, RadioOption};
use view::prelude::*;
use wire::{Field, UserGuildSettings};

/// `renderChannelOption`
fn render_channel_option((option, _): (ComboboxOption, bool)) -> Node {
    let channel = option.value.as_deref().and_then(|id| id.parse::<u64>().ok()).and_then(|id| channels().get_channel(Id(id)));
    jsx! {
        <span className={ChannelOptionLabel::row} data-flx="channel.channel-option-label.row">
            {channel.map(|channel| CHANNEL_ICON.call(slots::ChannelIcon {
                channel: Some(channel.id),
                kind: channel.kind,
                class_name: ChannelOptionLabel::icon.into(),
                data_flx: "channel.channel-option-label.icon".into(),
                size: None,
            }))}
            <span className={ChannelOptionLabel::label} data-flx="channel.channel-option-label.label">{option.label}</span>
        </span>
    }
}

fn number(value: &str) -> i64 {
    value.parse().unwrap_or(INHERIT)
}

fn title(text: impl Into<Str>, index: usize) -> Node {
    let flx = match index {
        1 => "guild.guild-notification-settings-modal.section-title".to_string(),
        index => format!("guild.guild-notification-settings-modal.section-title--{index}"),
    };
    jsx! { <h3 className={styles::sectionTitle} data-flx={flx}>{text.into()}</h3> }
}

fn level_options(first: Option<RadioOption>) -> Vec<RadioOption> {
    let level = |level: i64, name: &'static str| RadioOption::new(level.to_string(), name);
    first.into_iter().chain([
        level(ALL_MESSAGES, texts::NOTIFICATION_LEVEL_ALL_MESSAGES),
        level(ONLY_MENTIONS, texts::NOTIFICATION_LEVEL_ONLY_MENTIONS),
        level(NO_MESSAGES, texts::NOTIFICATION_LEVEL_NOTHING),
    ]).collect()
}

#[component]
fn NotificationOverrides(guild_id: Id) -> Node {
    let settings = user_guild_settings().get_settings_for_scope(Some(guild_id));
    let guild_level = user_guild_settings().get_guild_message_notifications(Some(guild_id));
    let all = channels().get_guild_channels(guild_id);
    let (categories, others): (Vec<_>, Vec<_>) = all.iter().partition(|channel| channel.kind == GUILD_CATEGORY);
    let options = categories.into_iter().chain(others)
        .map(|channel| ComboboxOption::new(channel.id.to_string(), channel.name.clone().unwrap_or_default()))
        .collect::<Vec<_>>();
    let known = settings.channel_overrides.clone();
    let add = move |value: Option<Str>| {
        let Some(id) = value.and_then(|value| value.parse().ok()).map(Id) else { return };
        if !known.contains_key(&id) {
            let new = wire::ChannelOverride { message_notifications: Field::Is(INHERIT), muted: Field::Is(false), ..Default::default() };
            update_channel_override(Some(guild_id), id, Some(&new), false);
        }
    };
    let mut overrides: Vec<_> = settings.channel_overrides.iter()
        .filter_map(|(id, over)| Some((channels().get_channel(*id)?, over.clone())))
        .collect();
    overrides.sort_by_key(|(channel, _)| (channel.position.unwrap_or(0), channel.id.to_string()));
    let header = |class_name: &'static str, flx: &'static str, text: Str| jsx! {
        <div className={class_name} data-flx={format!("guild.guild-notification-settings-modal.{flx}")}>{text}</div>
    };
    jsx! {
        <div className={styles::overridesSection} data-flx="guild.guild-notification-settings-modal.overrides-section">
            {title(tr!("Notification overrides"), 4)}
            <Combobox value={None} options={options} renderOption={Callback::new(render_channel_option)} onChange={add}
                placeholder={tr!("Select a channel or category")} data-flx="guild.guild-notification-settings-modal.select.add-override" />
            {(!settings.channel_overrides.is_empty()).then(|| jsx! {
                <div className={styles::overridesSection} data-flx="guild.guild-notification-settings-modal.overrides-section--2">
                    <div className={styles::overridesHeader} data-flx="guild.guild-notification-settings-modal.overrides-header">
                        {header(styles::overridesHeaderCellLeft, "overrides-header-cell-left", tr!("Channel or category"))}
                        {header(styles::overridesHeaderCell, "overrides-header-cell", tr!("All"))}
                        {header(styles::overridesHeaderCell, "overrides-header-cell--2", tr!("Mentions"))}
                        {header(styles::overridesHeaderCell, "overrides-header-cell--3", texts::NOTIFICATION_LEVEL_NOTHING.into())}
                        {header(styles::overridesHeaderCellMute, "overrides-header-cell-mute", tr!("Mute"))}
                    </div>
                    {overrides.into_iter().map(|(channel, over)| jsx! {
                        <NotificationOverrideItem key={channel.id.0} guildId={guild_id} channel={&channel} over={over} guildLevel={guild_level} />
                    }).collect::<Vec<_>>()}
                </div>
            })}
        </div>
    }
}

#[component]
pub fn GuildNotificationSettingsModal(guild_id: Id) -> Node {
    let scope = Some(guild_id);
    let Some(guild) = guilds().get_guild(guild_id) else { return Node::Empty };
    let settings = user_guild_settings().get_settings_for_scope(scope);
    let update = move |updates: UserGuildSettings| commands::update_guild_settings(scope, &updates, false);
    let member = users().current_user_id().and_then(|id| guild_members().get_member(guild_id, id));
    let mention_flags = member.map_or(preferences::NO_PREFERENCE, |member| member.mention_flags);
    let change_mention_preference = move |value: Str| {
        let params = GuildProfilePatch { mention_flags: Field::Is(number(&value) as u32), ..Default::default() };
        view::spawn(async move {
            let _ = guild_member_commands::update_profile(guild_id, params).await;
        });
    };
    let preference = |value: u32, name| RadioOption::new(value.to_string(), name);
    jsx! {
        <modal::Root size={ModalSize::Medium} data-flx="guild.guild-notification-settings-modal.modal-root">
            <modal::Header title={texts::NOTIFICATION_SETTINGS} data-flx="guild.guild-notification-settings-modal.modal-header" />
            <modal::Content data-flx="guild.guild-notification-settings-modal.modal-content">
                <div className={styles::container} data-flx="guild.guild-notification-settings-modal.container">
                    <div className={styles::section} data-flx="guild.guild-notification-settings-modal.section">
                        <Switch label={tr!("Mute {guildName}", guildName = guild.name.clone())}
                            description={tr!("Muting a community hides its unread badge and prevents notifications from appearing")}
                            value={settings.muted}
                            onChange={move |muted| update(UserGuildSettings { muted: Field::Is(muted), ..Default::default() })}
                            data-flx="guild.guild-notification-settings-modal.switch.update-guild-settings" />
                    </div>
                    <div className={styles::notificationSection} data-flx="guild.guild-notification-settings-modal.notification-section">
                        {title(texts::COMMUNITY_NOTIFICATION_SETTINGS, 1)}
                        <RadioGroup options={level_options(None)}
                            value={Some(user_guild_settings().get_guild_message_notifications(scope).to_string().into())}
                            onChange={move |value: Str| commands::update_message_notifications(scope, number(&value), None, false)}
                            aria-label={tr!("Community notification level")} />
                    </div>
                    {advanced_settings().unread_badge_customization_enabled().then(|| jsx! {
                        <div className={styles::notificationSection} data-flx="guild.guild-notification-settings-modal.notification-section--2">
                            {title(texts::UNREAD_BADGES, 2)}
                            <p className={styles::sectionDescription} data-flx="guild.guild-notification-settings-modal.section-description">
                                {tr!("Choose when this community shows an unread badge. \"Default\" preserves the normal unread indicator behaviour and respects mute.")}
                            </p>
                            <RadioGroup options={level_options(Some(RadioOption::new(INHERIT.to_string(), texts::DEFAULT_UNREAD_BADGES_OPTION)))}
                                value={Some(settings.unread_badges.map_or(INHERIT, i64::from).to_string().into())}
                                onChange={move |value: Str| {
                                    let level = Some(number(&value)).filter(|level| *level != INHERIT);
                                    commands::update_unread_badges_level(scope, level, None, false);
                                }}
                                aria-label={tr!("Community unread badge level")} />
                        </div>
                    })}
                    <div className={styles::suppressSection} data-flx="guild.guild-notification-settings-modal.suppress-section">
                        <Switch label={tr!("Suppress {everyoneMention} and {hereMention}", everyoneMention = EVERYONE_MENTION, hereMention = HERE_MENTION)}
                            value={settings.suppress_everyone}
                            onChange={move |value| update(UserGuildSettings { suppress_everyone: Field::Is(value), ..Default::default() })}
                            data-flx="guild.guild-notification-settings-modal.switch.update-guild-settings--2" />
                        <Switch label={tr!("Suppress all role mentions")} value={settings.suppress_roles}
                            onChange={move |value| update(UserGuildSettings { suppress_roles: Field::Is(value), ..Default::default() })}
                            data-flx="guild.guild-notification-settings-modal.switch.update-guild-settings--3" />
                    </div>
                    <div className={styles::notificationSection} data-flx="guild.guild-notification-settings-modal.notification-section--3">
                        {title(tr!("Reply mention preference"), 3)}
                        <p className={styles::sectionDescription} data-flx="guild.guild-notification-settings-modal.section-description--2">
                            {tr!("Override how replies to your messages handle the @mention in this community. \"Inherit from account\" uses your account-wide setting.")}
                        </p>
                        <RadioGroup options={vec![
                                preference(preferences::NO_PREFERENCE, tr!("Inherit from account")),
                                preference(preferences::PREFER_MENTION, tr!("Prefer @mention")),
                                preference(preferences::PREFER_NO_MENTION, tr!("Prefer no @mention")),
                            ]}
                            value={Some(mention_flags.to_string().into())} onChange={change_mention_preference}
                            aria-label={tr!("Reply mention preference for this community")} />
                    </div>
                    <div className={styles::mobilePushSection} data-flx="guild.guild-notification-settings-modal.mobile-push-section" />
                    <NotificationOverrides guildId={guild_id} />
                </div>
            </modal::Content>
        </modal::Root>
    }
}

pub fn open(guild_id: Id) {
    modal_commands::push(modal_commands::modal(move || jsx! { <GuildNotificationSettingsModal guildId={guild_id} /> }));
}
