// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/GuildNotificationSettingsModal.tsx

//! What one channel or category does differently.

use base::constants::channel_constants::channel_types;
use base::constants::notification_constants::message_notifications::{ALL_MESSAGES, INHERIT, NO_MESSAGES, ONLY_MENTIONS};
use base::{texts, tr, wire, Id};
use css::GuildNotificationSettingsModal as styles;
use icons::{Weight, XIcon};
use state::slots::{self, CHANNEL_ICON};
use state::user::user_guild_settings::ChannelOverride;
use state::user::user_guild_settings_commands::update_channel_override;
use state::{channels, Channel};
use std::rc::Rc;
use ui::checkbox::Checkbox;
use ui::components::form::Switch;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const LEVELS: [(i64, &str); 3] = [
    (ALL_MESSAGES, texts::NOTIFICATION_LEVEL_ALL_MESSAGES),
    (ONLY_MENTIONS, texts::NOTIFICATION_LEVEL_ONLY_MENTIONS),
    (NO_MESSAGES, texts::NOTIFICATION_LEVEL_NOTHING),
];

/// `name`, `name--2`, ...
fn numbered(name: &str, index: usize) -> String {
    let name = format!("guild.guild-notification-settings-modal.{name}");
    if index == 0 { name } else { format!("{name}--{}", index + 1) }
}

#[component]
pub fn NotificationOverrideItem(guild_id: Id, channel: Rc<Channel>, over: ChannelOverride, guild_level: i64) -> Node {
    let id = channel.id;
    let is_category = channel.kind == channel_types::GUILD_CATEGORY;
    let category = channel.parent_id.and_then(|id| channels().get_channel(id));
    let level = if over.message_notifications == INHERIT { guild_level } else { over.message_notifications };
    let change = move |updates: wire::ChannelOverride| update_channel_override(Some(guild_id), id, Some(&updates), false);
    let set_level = move |level| {
        move |_: bool| change(wire::ChannelOverride { message_notifications: wire::Field::Is(level), ..Default::default() })
    };
    let set_muted = move |muted| change(wire::ChannelOverride { muted: wire::Field::Is(muted), ..Default::default() });
    let mute_label = tr!("Mute channel");
    jsx! {
        <div className={styles::overrideItem} data-flx="guild.guild-notification-settings-modal.override-item">
            <div className={styles::overrideHeader} data-flx="guild.guild-notification-settings-modal.override-header">
                <div className={styles::channelInfo} data-flx="guild.guild-notification-settings-modal.channel-info">
                    {CHANNEL_ICON.call(slots::ChannelIcon {
                        channel: Some(id),
                        kind: channel.kind,
                        class_name: styles::channelIcon.into(),
                        data_flx: "guild.guild-notification-settings-modal.channel-icon".into(),
                        size: Some("1.25rem".into()),
                    })}
                    <div className={styles::channelDetails} data-flx="guild.guild-notification-settings-modal.channel-details">
                        <span className={styles::channelName} data-flx="guild.guild-notification-settings-modal.channel-name">
                            {channel.name.clone().unwrap_or_default()}
                        </span>
                        {(!is_category).then(|| jsx! {
                            <span className={styles::categoryName} data-flx="guild.guild-notification-settings-modal.category-name">
                                {match category {
                                    Some(category) => category.name.clone().unwrap_or_default(),
                                    None => tr!("No category"),
                                }}
                            </span>
                        })}
                    </div>
                </div>
                <button type="button" onClick={move || update_channel_override(Some(guild_id), id, None, false)} className={styles::removeButton}
                    aria-label={tr!("Remove override")} data-flx="guild.guild-notification-settings-modal.remove-button.remove-override">
                    <XIcon size={rem_from_px(14.0)} weight={Weight::Bold} data-flx="guild.guild-notification-settings-modal.x-icon" />
                </button>
            </div>
            <div className={styles::mobileOverrideOptions} data-flx="guild.guild-notification-settings-modal.mobile-override-options">
                {LEVELS.iter().enumerate().map(|(index, (one, label))| jsx! {
                    <Switch key={index} label={*label} value={level == *one} onChange={set_level(*one)} compact
                        data-flx={numbered("switch.override-notification-change", index)} />
                }).collect::<Vec<_>>()}
                <Switch label={mute_label.clone()} value={over.muted} onChange={set_muted} compact
                    data-flx="guild.guild-notification-settings-modal.switch.override-mute-change" />
            </div>
            <div className={styles::desktopNotificationOptions} data-flx="guild.guild-notification-settings-modal.desktop-notification-options">
                {LEVELS.iter().enumerate().map(|(index, (one, label))| jsx! {
                    <div key={index} className={styles::checkboxCell} data-flx={numbered("checkbox-cell", index)}>
                        <Checkbox checked={level == *one} onChange={Callback::new(set_level(*one))} aria-label={*label}
                            data-flx={numbered("checkbox.override-notification-change", index)} />
                    </div>
                }).collect::<Vec<_>>()}
                <div className={styles::checkboxCell} data-flx={numbered("checkbox-cell", 3)}>
                    <Checkbox checked={over.muted} onChange={Callback::new(set_muted)} aria-label={mute_label}
                        data-flx="guild.guild-notification-settings-modal.checkbox.override-mute-change" />
                </div>
            </div>
        </div>
    }
}
