// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/ChannelWebhooksTab.tsx

use crate::said;
use crate::webhook::use_webhook_updates::use_webhook_updates;
use crate::webhook::webhook_list_item::{webhook_channels, WebhookList};
use crate::webhook::webhook_utils::generate_webhook_name;
use base::constants::thread_constants::WEBHOOK_CHANNEL_TYPES;
use base::{texts, tr, Id, Permissions};
use css::ChannelWebhooksTab as styles;
use icons::{RobotIcon, WarningOctagonIcon};
use state::guild::webhook_commands;
use state::guild::webhooks::FetchStatus;
use state::permissions::permission_utils::format_permission_label;
use state::user::account_limit_utils::handle_account_limited_error;
use state::{channels, permission, webhooks};
use std::rc::Rc;
use ui::commands::toast_commands;
use ui::components::spinner::Spinner;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::shared::{StatusAction, StatusSlate};
use ui::Button;
use view::prelude::*;

const TAB: &str = "webhooks";

fn fetch(guild_id: Id, channel_id: Id) {
    view::spawn(async move {
        let _ = webhook_commands::fetch_channel_webhooks(guild_id, channel_id).await;
    });
}

#[component]
pub fn ChannelWebhooksTab(channel_id: Id) -> Node {
    let channel = channels().get_channel(channel_id);
    let guild_id = channel.as_ref().and_then(|channel| channel.guild_id);
    let can_manage = guild_id.is_some() && channel.as_ref().is_some_and(|channel| permission().can(Permissions::MANAGE_WEBHOOKS, channel));
    let status = webhooks().get_channel_fetch_status(channel_id);
    let mut found = webhooks().get_channel_webhooks(channel_id).unwrap_or_default();
    use_effect((status, guild_id, channel_id, can_manage), move || {
        if let (Some(guild_id), true, FetchStatus::Idle) = (guild_id, can_manage, status) {
            fetch(guild_id, channel_id);
        }
    });
    let updates = Rc::new(use_webhook_updates(TAB, can_manage, found.clone()));
    let header = jsx! {
        <div data-flx="channel.channel-tabs.channel-webhooks-tab.div">
            <h2 className={styles::header} data-flx="channel.channel-tabs.channel-webhooks-tab.header">{said(tr!("Webhooks"))}</h2>
            <p className={styles::description} data-flx="channel.channel-tabs.channel-webhooks-tab.description">
                {said(tr!("Manage incoming webhooks that can post messages into this channel."))}
            </p>
        </div>
    };
    let Some(guild_id) = guild_id.filter(|_| channel.is_some_and(|channel| WEBHOOK_CHANNEL_TYPES.contains(&channel.kind))) else {
        return jsx! {
            <div className={styles::container} data-flx="channel.channel-tabs.channel-webhooks-tab.container">
                {header}
                <div className={styles::messageBox} data-flx="channel.channel-tabs.channel-webhooks-tab.message-box">
                    {said(tr!("This channel does not support webhooks."))}
                </div>
            </div>
        };
    };
    found.retain(|webhook| !webhook.is_channel_follower());
    let create = move || {
        view::spawn(async move {
            match webhook_commands::create_webhook(channel_id, generate_webhook_name(), None).await {
                Ok(_) => {
                    toast_commands::brief_success(tr!("Webhook created"));
                    fetch(guild_id, channel_id);
                }
                Err(error) if handle_account_limited_error(&error) => {}
                Err(_) => show_generic_error_modal(Some(tr!("Failed to create webhook")), texts::TRY_AGAIN_IN_A_MOMENT),
            }
        });
    };
    let list = match status {
        FetchStatus::Pending => jsx! {
            <div className={styles::spinnerContainer} data-flx="channel.channel-tabs.channel-webhooks-tab.spinner-container">
                <Spinner data-flx="channel.channel-tabs.channel-webhooks-tab.spinner" />
            </div>
        },
        FetchStatus::Error => jsx! {
            <StatusSlate icon={WarningOctagonIcon::ICON} title={said(tr!("Failed to load webhooks"))} fullHeight
                description={said(tr!("There was an error loading the webhooks for this channel. Try again."))}
                actions={vec![StatusAction::new(texts::TRY_AGAIN, move || fetch(guild_id, channel_id))]} />
        },
        FetchStatus::Success if !found.is_empty() => jsx! {
            <div className={styles::webhooksList} data-flx="channel.channel-tabs.channel-webhooks-tab.webhooks-list">
                <WebhookList webhooks={found} updates={updates} options={webhook_channels(guild_id)} />
            </div>
        },
        FetchStatus::Success => {
            let action = can_manage.then(|| StatusAction::new(said(tr!("Create webhook")), create));
            jsx! {
                <StatusSlate icon={RobotIcon::ICON} title={said(tr!("No webhooks"))} fullHeight actions={action.into_iter().collect::<Vec<_>>()}
                    description={said(tr!("There are no webhooks configured for this channel. Create a webhook to allow external applications to post messages."))} />
            }
        },
        FetchStatus::Idle => Node::Empty,
    };
    jsx! {
        <div className={styles::container} data-flx="channel.channel-tabs.channel-webhooks-tab.container--2">
            {header}
            {if can_manage {
                jsx! {
                    <div className={styles::buttonContainer} data-flx="channel.channel-tabs.channel-webhooks-tab.button-container">
                        <Button onClick={create} disabled={status == FetchStatus::Pending} small data-flx="channel.channel-tabs.channel-webhooks-tab.button.create-quick">
                            {said(tr!("Create webhook"))}
                        </Button>
                    </div>
                }
            } else {
                let label = format_permission_label(Permissions::MANAGE_WEBHOOKS, false);
                jsx! {
                    <div className={styles::messageBox} data-flx="channel.channel-tabs.channel-webhooks-tab.message-box--2">
                        {said(tr!("You need the \"{label}\" permission to view and edit webhooks for this channel.", label))}
                    </div>
                }
            }}
            {list}
        </div>
    }
}
