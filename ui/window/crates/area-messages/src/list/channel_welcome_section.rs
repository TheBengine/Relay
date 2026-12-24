// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelWelcomeSection.tsx

use base::constants::account_tier_constants::account_tiers;
use base::constants::channel_constants::channel_types;
use base::tr;
use css::ChannelWelcomeSection as styles;
use state::slots::{self, ChannelIcon};
use state::{guilds, users, Channel};
use std::rc::Rc;
use ui::i18n::Trans;
use view::prelude::*;

const MS_PER_DAY: f64 = 86_400_000.0;

/// What stands above the first message of a channel.
#[component]
pub fn ChannelWelcomeSection(channel: Rc<Channel>) -> Node {
    let recipient = channel.recipient_ids.first().and_then(|id| users().get_user(*id)).map(|user| user.id);
    match (channel.kind, recipient) {
        (channel_types::DM, Some(user)) => return slots::DM_WELCOME_SECTION.call((user, channel)),
        (channel_types::DM_PERSONAL_NOTES, Some(user)) => return slots::PERSONAL_NOTES_WELCOME_SECTION.call(user),
        (channel_types::GROUP_DM, _) => return slots::GROUP_DM_WELCOME_SECTION.call(channel),
        _ if channel.is_thread() => return slots::THREAD_WELCOME_SECTION.call(channel),
        _ => {}
    }
    let name = format!("#{}", channel.name.as_deref().unwrap_or_default());
    let is_visiting = channel.guild_id.and_then(|id| guilds().get_guild(id)).is_some_and(|guild| guild.visiting);
    let history_limited = users().current_user().filter(|_| is_visiting).is_some_and(|visitor| {
        let days = f64::from(visitor.guild_visit_history_days());
        visitor.account_tier() != account_tiers::VERIFIED && channel.created_at() < base::time::now() - days * MS_PER_DAY
    });
    let icon = ChannelIcon {
        size: None,
        channel: Some(channel.id),
        kind: channel.kind,
        class_name: styles::iconSize.into(),
        data_flx: "channel.channel-welcome-section.icon-size".into(),
    };
    jsx! {
        <div className={styles::container} data-flx="channel.channel-welcome-section.container">
            <div className={cx!["pointer-events-none", styles::channelIcon]}
                data-flx="channel.channel-welcome-section.pointer-events-none">
                {slots::CHANNEL_ICON.call(icon)}
            </div>
            <h1 className={styles::heading} data-flx="channel.channel-welcome-section.heading">
                <Trans>{tr!("Welcome to {channel_display_name}", channel_display_name = name.clone())}</Trans>
            </h1>
            <p className={styles::description} data-flx="channel.channel-welcome-section.description">
                <Trans>
                    {if history_limited {
                        tr!("Older messages are visible after you join.")
                    } else {
                        tr!("This is the start of {channel_display_name}.", channel_display_name = name)
                    }}
                </Trans>
            </p>
        </div>
    }
}
