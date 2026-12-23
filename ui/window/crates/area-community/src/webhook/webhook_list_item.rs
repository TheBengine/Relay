// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/webhook/components/WebhookListItem.tsx. As in Relay's communities: no picture, and the
// secret address stays with Relay. Channels followed from other communities (FollowedChannelListItem) are left out.

use super::use_webhook_updates::{WebhookPatch, WebhookUpdates};
use crate::said;
use base::constants::thread_constants::WEBHOOK_CHANNEL_TYPES;
use base::{tr, Id};
use css::WebhookListItem as styles;
use icons::{CaretDownIcon, CopySimpleIcon, TrashSimpleIcon, Weight};
use shared::channel_option::render_channel_option;
use state::channels;
use state::guild::webhook_commands;
use state::guild::webhooks::Webhook;
use state::relay::relay_guild_admin::relay_webhook;
use state::user::date_formatting::get_formatted_short_date;
use std::rc::Rc;
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::toast_commands;
use ui::components::form::Input;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::{Button, ButtonVariant};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

/// The channels of the community that can have webhooks.
pub fn webhook_channels(guild_id: Id) -> Vec<ComboboxOption> {
    let all = channels().get_guild_channels(guild_id);
    let fits = all.into_iter().filter(|channel| WEBHOOK_CHANNEL_TYPES.contains(&channel.kind));
    fits.map(|channel| ComboboxOption::new(channel.id.to_string(), channel.name.clone().unwrap_or_else(|| tr!("Unknown channel")))).collect()
}

/// The list, with the channel's name on each where `named` answers one.
#[component]
pub fn WebhookList(webhooks: Vec<Rc<Webhook>>, updates: Rc<WebhookUpdates>, options: Vec<ComboboxOption>, named: Option<Callback<Id, Option<Str>>>) -> Node {
    let expanded = use_state(Vec::<Id>::new);
    webhooks
        .into_iter()
        .map(|webhook| {
            let id = webhook.id;
            let toggle = move |open: bool| {
                expanded.update(|expanded| {
                    expanded.retain(|known| *known != id);
                    if open {
                        expanded.push(id);
                    }
                })
            };
            let channel_name = named.as_ref().and_then(|named| named.call(webhook.channel_id));
            jsx! {
                <WebhookListItem key={id.0} webhook={webhook} channelName={channel_name} onUpdate={updates.on_update.clone()} options={options.clone()}
                    isExpanded={expanded.with(|expanded| expanded.contains(&id))} onExpandedChange={toggle} formVersion={updates.form_version} />
            }
        })
        .collect::<Vec<Node>>()
        .into_node()
}

fn toast(answer: Result<Str, Str>) {
    let _ = match answer {
        Ok(text) => toast_commands::success(text),
        Err(text) => toast_commands::error(text),
    };
}

#[component]
fn WebhookListItem(
    webhook: Rc<Webhook>,
    channel_name: Option<Str>,
    on_update: Callback<(Id, WebhookPatch)>,
    options: Vec<ComboboxOption>,
    is_expanded: bool,
    on_expanded_change: Callback<bool>,
    form_version: u32,
) -> Node {
    let id = webhook.id;
    let is_deleting = use_state(|| false);
    let selected_channel = use_state(|| webhook.channel_id);
    let current_name = use_state(|| webhook.name.clone());
    let renew_ask = use_state(|| false);
    let renewing = use_state(|| false);
    use_effect((form_version, webhook.name.clone(), webhook.channel_id), with!((webhook) move || {
        current_name.set(webhook.name.clone());
        selected_channel.set(webhook.channel_id);
    }));
    let name = current_name.get();
    let rename = with!((on_update) move |name: Str| on_update.call((id, WebhookPatch { name: Some(name), channel: None })));
    let on_blur = with!((rename, name, webhook) move || if name != webhook.name {
        rename(name.clone());
    });
    let on_channel = with!((webhook) move |value: Option<Str>| {
        let channel = value.and_then(|id| id.parse().ok()).map(Id);
        if let Some(channel) = channel.filter(|channel| *channel != webhook.channel_id) {
            selected_channel.set(channel);
            on_update.call((id, WebhookPatch { name: None, channel: Some(channel) }));
        }
    });
    let copy = move || view::spawn(async move { toast(relay_webhook::copy(id).await) });
    let renew = move || {
        if !renew_ask.get() {
            return renew_ask.set(true);
        }
        renewing.set(true);
        view::spawn(async move {
            toast(relay_webhook::renew(id).await);
            renewing.set(false);
            renew_ask.set(false);
        });
    };
    let delete = move || {
        is_deleting.set(true);
        view::spawn(async move {
            if webhook_commands::delete_webhook(id).await.is_err() {
                show_generic_error_modal(None, tr!("Couldn't delete this webhook"));
            }
            is_deleting.set(false);
        });
    };
    let creator = webhook.creator().map_or_else(|| tr!("Unknown user"), |user| user.display_name());
    let created = tr!("Created by {creator} on {createdAt}", creator = creator, createdAt = get_formatted_short_date(webhook.created_at()));
    let tag = |class: &'static str, flx: &'static str| {
        channel_name.as_ref().map(|name| jsx! { <span className={class} data-flx={flx}>{"#"}{name}</span> })
    };
    let note = style! { "white-space" => "normal", "margin" => "0px" };
    let details = is_expanded.then(|| jsx! {
        <div className={styles::details} data-flx="webhook.webhook-list-item.details">
            <div className={styles::detailsRow} data-flx="webhook.webhook-list-item.details-row">
                <div className={styles::fields} data-flx="webhook.webhook-list-item.fields">
                    <div className={styles::fieldsRow} data-flx="webhook.webhook-list-item.fields-row">
                        <div className={styles::fieldGrow} data-flx="webhook.webhook-list-item.field-grow">
                            <Input id={format!("webhook-name-{id}")} label={tr!("Name")} value={&name} placeholder={tr!("Webhook name")}
                                onChange={move |event: AnyEvent| {
                                    let name: Str = event.value().into();
                                    current_name.set(name.clone());
                                    rename(name);
                                }}
                                onBlur={on_blur} data-flx="webhook.webhook-list-item.input.set-current-name" />
                        </div>
                        {(!options.is_empty()).then(|| jsx! {
                            <div className={styles::fieldGrow} data-flx="webhook.webhook-list-item.field-grow--2">
                                <Combobox label={tr!("Channel")} value={Some(selected_channel.get().to_string().into())} options={options}
                                    renderOption={render_channel_option} onChange={on_channel} data-flx="webhook.webhook-list-item.select.channel-change" />
                            </div>
                        })}
                    </div>
                    <div className={styles::urlWrapper} data-flx="webhook.webhook-list-item.relay-address">
                        <span className={styles::label}>{relay_webhook::ADDRESS_LABEL}</span>
                        <p className={styles::truncate} style={note.clone()}>{relay_webhook::ADDRESS_NOTE}</p>
                        {renew_ask.get().then(|| jsx! { <p className={styles::truncate} style={note}>{relay_webhook::RENEW_WARNING}</p> })}
                    </div>
                </div>
            </div>
            <div className={styles::actions} data-flx="webhook.webhook-list-item.actions">
                <Button variant={ButtonVariant::Secondary} small onClick={copy} data-flx="webhook.webhook-list-item.button.copy"
                    leftIcon={jsx! { <CopySimpleIcon className={styles::iconSmall} weight={Weight::Fill} data-flx="webhook.webhook-list-item.icon-small" /> }}>
                    {relay_webhook::COPY}
                </Button>
                <Button variant={if renew_ask.get() { ButtonVariant::Danger } else { ButtonVariant::Secondary }} small onClick={renew}
                    submitting={renewing.get()} data-flx="webhook.webhook-list-item.button.relay-renew">
                    {if renew_ask.get() { relay_webhook::RENEW_CONFIRM } else { relay_webhook::RENEW }}
                </Button>
                <Button variant={ButtonVariant::Danger} small onClick={delete} submitting={is_deleting.get()} data-flx="webhook.webhook-list-item.button.delete"
                    leftIcon={jsx! { <TrashSimpleIcon className={styles::iconSmall} weight={Weight::Fill} data-flx="webhook.webhook-list-item.icon-small--2" /> }}>
                    {said(tr!("Delete webhook"))}
                </Button>
            </div>
        </div>
    });
    jsx! {
        <div className={styles::container} data-flx="webhook.webhook-list-item.container">
            <FocusRing offset={-2.0} data-flx="webhook.webhook-list-item.focus-ring">
                <button type="button" className={styles::headerButton} onClick={move || on_expanded_change.call(!is_expanded)} aria-expanded={is_expanded}
                    aria-label={tr!("Webhook {currentName}", currentName = name.clone())} data-flx="webhook.webhook-list-item.header-button.set-expanded">
                    <div className={styles::left} data-flx="webhook.webhook-list-item.left">
                        <div className={styles::textBlock} data-flx="webhook.webhook-list-item.text-block">
                            <div className={styles::titleRow} data-flx="webhook.webhook-list-item.title-row">
                                <span className={styles::name} data-flx="webhook.webhook-list-item.name">{&name}</span>
                                {tag(styles::channelTag, "webhook.webhook-list-item.channel-tag")}
                            </div>
                            <div className={styles::metaRow} data-flx="webhook.webhook-list-item.meta-row">
                                <span className={styles::truncate} data-flx="webhook.webhook-list-item.truncate">{said(created)}</span>
                                {tag(styles::channelTagMobile, "webhook.webhook-list-item.channel-tag-mobile")}
                            </div>
                        </div>
                    </div>
                    <CaretDownIcon className={cx![styles::chevron, (is_expanded, styles::chevronExpanded)]} weight={Weight::Bold}
                        data-flx="webhook.webhook-list-item.chevron" />
                </button>
            </FocusRing>
            {details}
        </div>
    }
}
