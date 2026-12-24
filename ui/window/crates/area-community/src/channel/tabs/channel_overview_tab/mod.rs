// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/ChannelOverviewTab.tsx
//
// Relay has no kinds to change to, no voice settings, and no age or content notices here.

pub mod channel_overview_topic_editor;
pub mod safety_sections;
pub mod settings_control_row;
pub mod shared;
pub mod slowmode_control;

use base::constants::channel_constants::{channel_types, GUILD_TEXT_BASED_CHANNEL_TYPES};
use base::{tr, Id, Permissions};
use channel_overview_topic_editor::ChannelOverviewTopicEditor;
use css::ChannelOverviewTab as styles;
use rx::untracked;
use shared::{remote_values_for, use_unsaved_overview, FormInputs, Patch, SLOWMODE};
use slowmode_control::SlowmodeControl;
use state::app::i18n_display_constants::{EXAMPLE_GENERAL_CHANNEL_NAME, EXAMPLE_URL};
use state::channel::channel_commands;
use state::{channels, permission};
use ui::commands::toast_commands;
use ui::components::form::{use_form, use_form_submit, use_remote_form_reset, Form, Input, RemoteFormReset, Rules};
use ui::field;
use view::prelude::*;

#[component]
pub fn ChannelOverviewTab(channel_id: Id) -> Node {
    let channel = channels().get_channel(channel_id);
    let can_manage = channel.as_deref().is_some_and(|channel| permission().can(Permissions::MANAGE_CHANNELS, channel));
    let form = use_form(FormInputs::default);
    // The topic the field was last given, and how often that has happened.
    let topic = use_state(with!((channel) move || {
        let topic = channel.and_then(|channel| channel.topic.clone());
        (topic.unwrap_or_default(), 0u32)
    }));
    let RemoteFormReset { reset_to_remote_values, commit_remote_values } = use_remote_form_reset(
        form,
        channel_id,
        channel.as_deref().map(remote_values_for),
        None,
        FormInputs::clone,
        move |values, _| topic.update(|topic| *topic = (values.topic.clone().into(), topic.1 + 1)),
    );
    let save = use_form_submit(form, &["name", "topic", "url"], "name", move |values: FormInputs| {
        let commit = commit_remote_values.clone();
        async move {
            let Some(channel) = untracked(|| channels().get_channel(channel_id)).filter(|_| can_manage) else {
                toast_commands::brief_success(tr!("Channel updated"));
                return Ok(());
            };
            let mut patch = Patch::default();
            patch.set("name", values.name.as_str());
            if GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind) {
                patch.set("topic", values.topic.as_str());
                patch.set("rate_limit_per_user", values.slowmode);
            } else if channel.kind == channel_types::GUILD_LINK {
                patch.set("url", values.url.as_str());
            }
            channel_commands::update(channel_id, &patch.0).await?;
            commit.call(values);
            toast_commands::brief_success(tr!("Channel updated"));
            Ok(())
        }
    });
    use_unsaved_overview(form, reset_to_remote_values, save.clone());
    let Some(channel) = channel else { return Node::Empty };
    let is_category = channel.is_guild_category();
    let (label, placeholder) = match is_category {
        true => (tr!("Category name"), tr!("My category")),
        false => (tr!("Channel name"), EXAMPLE_GENERAL_CHANNEL_NAME.into()),
    };
    jsx! {
        <div className={styles::sectionWrapper} data-flx="channel.channel-tabs.channel-overview-tab.section-wrapper">
            <Form onSubmit={save} data-flx="channel.channel-tabs.channel-overview-tab.form.save">
                {can_manage.then(|| jsx! {
                    <div className={styles::settingsGroup} data-flx="channel.channel-tabs.channel-overview-tab.settings-group">
                        <Input data-flx="channel.channel-tabs.channel-overview-tab.input.text" {..form.register(field!(name), Rules::new())}
                            type="text" label={label} placeholder={placeholder} minLength={1} maxLength={100} error={form.error("name")} />
                        {(channel.kind == channel_types::GUILD_LINK).then(|| jsx! {
                            <Input data-flx="channel.channel-tabs.channel-overview-tab.input.url" {..form.register(field!(url), Rules::new())}
                                type="url" label={tr!("URL")} placeholder={EXAMPLE_URL} error={form.error("url")} />
                        })}
                    </div>
                })}
                {(can_manage && GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind)).then(|| jsx! {
                    <div className={styles::settingsGroup} data-flx="channel.channel-tabs.channel-overview-tab.settings-group--2">
                        <ChannelOverviewTopicEditor channel={channel.clone()} form={form} filled={topic.get()} />
                        <SlowmodeControl form={form} field={SLOWMODE} />
                    </div>
                })}
            </Form>
        </div>
    }
}
