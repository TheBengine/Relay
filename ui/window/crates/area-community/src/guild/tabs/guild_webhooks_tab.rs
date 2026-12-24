// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/GuildWebhooksTab.tsx

use crate::channel::channel_settings_constants::webhooks_path;
use crate::said;
use crate::webhook::use_webhook_updates::use_webhook_updates;
use crate::webhook::webhook_list_item::{webhook_channels, WebhookList};
use base::{texts, tr, Id, Permissions};
use css::GuildWebhooksTab as styles;
use icons::{RobotIcon, WarningCircleIcon};
use base::match_sorter::locale_compare;
use state::guild::webhook_commands;
use state::guild::webhooks::FetchStatus;
use state::permissions::permission::On;
use state::permissions::permission_utils::format_permission_label;
use state::{channels, permission, webhooks};
use std::rc::Rc;
use ui::components::spinner::Spinner;
use ui::dialogs::shared::{StatusAction, StatusSlate};
use view::prelude::*;

const TAB: &str = "webhooks";

fn fetch(guild_id: Id) {
    view::spawn(async move {
        let _ = webhook_commands::fetch_guild_webhooks(guild_id).await;
    });
}

fn channel_name(id: Id) -> Str {
    channels().get_channel(id).and_then(|channel| channel.name.clone()).unwrap_or_else(|| tr!("Unknown channel"))
}

#[component]
pub fn GuildWebhooksTab(guild_id: Id) -> Node {
    let can_manage = permission().can(Permissions::MANAGE_WEBHOOKS, On::Guild(guild_id));
    let status = webhooks().get_guild_fetch_status(guild_id);
    let mut found = webhooks().get_guild_webhooks(guild_id);
    use_effect((status, guild_id, can_manage), move || {
        if can_manage && status == FetchStatus::Idle {
            fetch(guild_id);
        }
    });
    let updates = Rc::new(use_webhook_updates(TAB, can_manage, found.clone()));
    found.retain(|webhook| !webhook.is_channel_follower());
    found.sort_by(|a, b| locale_compare(&channel_name(a.channel_id), &channel_name(b.channel_id)).then_with(|| locale_compare(&a.name, &b.name)));
    let list = match status {
        FetchStatus::Pending => jsx! {
            <div className={styles::spinnerContainer} data-flx="guild.guild-tabs.guild-webhooks-tab.spinner-container">
                <Spinner data-flx="guild.guild-tabs.guild-webhooks-tab.spinner" />
            </div>
        },
        FetchStatus::Error => jsx! {
            <StatusSlate icon={WarningCircleIcon::ICON} title={tr!("Failed to load webhooks")} fullHeight
                description={tr!("There was an error loading the webhooks. Try again.")}
                actions={vec![StatusAction::new(texts::TRY_AGAIN, move || fetch(guild_id))]} />
        },
        FetchStatus::Success if !found.is_empty() => jsx! {
            <div className={styles::webhookList} data-flx="guild.guild-tabs.guild-webhooks-tab.webhook-list">
                <WebhookList webhooks={found} updates={updates} options={webhook_channels(guild_id)} named={Callback::new(|id| Some(channel_name(id)))} />
            </div>
        },
        FetchStatus::Success => jsx! {
            <StatusSlate icon={RobotIcon::ICON} title={said(tr!("No webhooks"))} fullHeight
                description={said(tr!("This community doesn't have any webhooks yet. Go to {path} to create one.", path = webhooks_path()))} />
        },
        FetchStatus::Idle => Node::Empty,
    };
    jsx! {
        <div className={styles::container} data-flx="guild.guild-tabs.guild-webhooks-tab.container">
            <div className={styles::header} data-flx="guild.guild-tabs.guild-webhooks-tab.header">
                <h2 className={styles::title} data-flx="guild.guild-tabs.guild-webhooks-tab.title">{said(tr!("Webhooks"))}</h2>
                <p className={styles::subtitle} data-flx="guild.guild-tabs.guild-webhooks-tab.subtitle">
                    {said(tr!("View and manage every webhook configured across your community."))}
                </p>
            </div>
            {if can_manage {
                jsx! {
                    <div className={styles::infoBox} data-flx="guild.guild-tabs.guild-webhooks-tab.info-box">
                        {said("To create a webhook, open ")}
                        <strong data-flx="guild.guild-tabs.guild-webhooks-tab.strong">{said(webhooks_path())}</strong>
                        {said(". You can still edit and organise all existing webhooks here.")}
                    </div>
                }
            } else {
                let label = format_permission_label(Permissions::MANAGE_WEBHOOKS, false);
                jsx! {
                    <div className={styles::notice} data-flx="guild.guild-tabs.guild-webhooks-tab.notice">
                        {said(tr!("You need the \"{label}\" permission to view and edit webhooks for this community.", label))}
                    </div>
                }
            }}
            {list}
        </div>
    }
}
