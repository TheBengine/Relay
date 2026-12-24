// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/settings/ForumOverviewTab.tsx and
// threads/components/ThreadDefaultsSection.tsx

use super::forum_tag_pill::{EmojiField, EmojiFieldNames};
use super::forum_tag_settings::ForumTagSettings;
use crate::channel::tabs::channel_overview_tab::safety_sections::{AgeRestrictionSection, ContentWarningSection};
use crate::channel::tabs::channel_overview_tab::settings_control_row::SettingsControlRow;
use crate::channel::tabs::channel_overview_tab::shared::{remote_values_for, some_text, use_unsaved_overview, FormInputs, Patch, SLOWMODE};
use crate::channel::tabs::channel_overview_tab::slowmode_control::SlowmodeControl;
use crate::channel::tabs::channel_overview_tab::ChannelOverviewTab;
use base::constants::thread_constants::{channel_flags, forum_layout_types, forum_sort_order_types, FORUM_TOPIC_MAX_LENGTH};
use base::{tr, Id, Permissions};
use css::ChannelOverviewTab as styles;
use rx::untracked;
use serde_json::json;
use state::app::i18n_display_constants::EXAMPLE_GENERAL_CHANNEL_NAME;
use state::forum::forum_channel_utils::is_media_channel;
use state::forum::forum_commands;
use state::{channels, permission, thread_guilds, Channel};
use std::rc::Rc;
use ui::commands::toast_commands;
use ui::components::form::{
    use_form, use_form_submit, use_remote_form_reset, Field, Form, FormHandle, Input, RemoteFormReset, Rules, Switch, Textarea,
};
use ui::field;
use ui::radio_group::{RadioGroup, RadioOption};
use view::prelude::*;

type Number = Field<FormInputs, u32>;
const SORT_ORDER: Number = field!(default_sort_order);
const LAYOUT: Number = field!(default_forum_layout);
const AUTO_ARCHIVE: Number = field!(default_auto_archive_duration);
const THREAD_SLOWMODE: Number = field!(default_thread_rate_limit_per_user);

/// A row with a choice between numbers.
#[component]
fn ChoiceRow(
    form: FormHandle<FormInputs>,
    field: Field<FormInputs, u32>,
    label: Str,
    description: Option<Str>,
    options: Vec<(u32, Str)>,
    data_flx: &'static str,
    group_flx: &'static str,
) -> Node {
    let control = form.control(field, Rules::new());
    let options = options.into_iter().map(|(value, name)| RadioOption::new(value.to_string(), name)).collect::<Vec<_>>();
    jsx! {
        <SettingsControlRow label={label.clone()} description={description} dataFlx={data_flx}>
            <RadioGroup aria-label={label} value={control.value.to_string()} options={options} data-flx={group_flx}
                onChange={move |value: Str| if let Ok(value) = value.parse() { control.on_change.call(value) }} />
        </SettingsControlRow>
    }
}

fn patch_of(form: FormHandle<FormInputs>, forum: &Channel, data: &FormInputs) -> Patch {
    let is_media = is_media_channel(forum);
    let mut patch = Patch::default();
    if form.is_field_dirty(field!(name)) {
        patch.set("name", data.name.as_str());
    }
    if form.is_field_dirty(field!(topic)) {
        patch.set("topic", some_text(&data.topic));
    }
    if form.is_field_dirty(field!(slowmode)) {
        patch.set("rate_limit_per_user", data.slowmode);
    }
    if form.is_field_dirty(field!(default_auto_archive_duration)) {
        patch.set("default_auto_archive_duration", data.default_auto_archive_duration);
    }
    if form.is_field_dirty(field!(default_thread_rate_limit_per_user)) {
        patch.set("default_thread_rate_limit_per_user", data.default_thread_rate_limit_per_user);
    }
    if form.is_field_dirty(field!(default_reaction)) {
        let reaction = data.default_reaction.as_ref().map(|emoji| json!({ "emoji_id": emoji.emoji_id, "emoji_name": emoji.emoji_name }));
        patch.set("default_reaction_emoji", reaction);
    }
    if form.is_field_dirty(field!(default_sort_order)) {
        patch.set("default_sort_order", data.default_sort_order);
    }
    if form.is_field_dirty(field!(default_forum_layout)) && !is_media {
        patch.set("default_forum_layout", data.default_forum_layout);
    }
    if form.is_field_dirty(field!(require_tag)) || form.is_field_dirty(field!(hide_media_download)) {
        let mut flags = forum.flags() & !(channel_flags::REQUIRE_TAG | channel_flags::HIDE_MEDIA_DOWNLOAD_OPTIONS);
        if data.require_tag {
            flags |= channel_flags::REQUIRE_TAG;
        }
        if is_media && data.hide_media_download {
            flags |= channel_flags::HIDE_MEDIA_DOWNLOAD_OPTIONS;
        }
        patch.set("flags", flags);
    }
    if form.is_field_dirty(field!(nsfw_override)) {
        patch.set("nsfw_override", data.nsfw_override);
    }
    if form.is_field_dirty(field!(content_warning_level)) {
        patch.set("content_warning_level", data.content_warning_level);
    }
    if form.is_field_dirty(field!(content_warning_text)) {
        patch.set("content_warning_text", some_text(&data.content_warning_text).map(str::trim));
    }
    patch
}

#[component]
fn ForumOverviewForm(forum: Rc<Channel>) -> Node {
    let forum_id = forum.id;
    let is_media = is_media_channel(&forum);
    let form = use_form(with!((forum) move || remote_values_for(&forum)));
    let RemoteFormReset { reset_to_remote_values, commit_remote_values } =
        use_remote_form_reset(form, forum_id, Some(remote_values_for(&forum)), None, FormInputs::clone, |_, _| ());
    let save = use_form_submit(form, &["name", "topic"], "name", move |data: FormInputs| {
        let commit = commit_remote_values.clone();
        async move {
            let Some(forum) = untracked(|| channels().get_channel(forum_id)) else { return Ok(()) };
            let patch = untracked(|| patch_of(form, &forum, &data));
            if !patch.0.is_empty() {
                forum_commands::update_forum_channel(&forum, &patch.0).await?;
            }
            commit.call(data);
            toast_commands::brief_success(tr!("Channel updated"));
            Ok(())
        }
    });
    use_unsaved_overview(form, reset_to_remote_values, save.clone());
    let topic = form.control(field!(topic), Rules::new());
    let require_tag = form.control(field!(require_tag), Rules::new());
    let hide_media_download = form.control(field!(hide_media_download), Rules::new());
    let reaction = form.control(field!(default_reaction), Rules::new());
    jsx! {
        <div className={styles::sectionWrapper} data-flx="forum.settings.forum-overview-tab.forum-overview-form.div">
            <Form onSubmit={save} data-flx="forum.settings.forum-overview-tab.forum-overview-form.form.save">
                <div className={styles::settingsGroup} data-flx="forum.settings.forum-overview-tab.forum-overview-form.div--2">
                    <Input data-flx="forum.settings.forum-overview-tab.forum-overview-form.input.text" {..form.register(field!(name), Rules::new())}
                        type="text" label={tr!("Channel name")} placeholder={EXAMPLE_GENERAL_CHANNEL_NAME} minLength={1} maxLength={100}
                        error={form.error("name")} />
                    <Textarea data-flx="forum.settings.forum-overview-tab.forum-overview-form.textarea" name="topic" value={Str::from(topic.value)}
                        onChange={move |e: AnyEvent| topic.on_change.call(e.value())} label={tr!("Post guidelines")}
                        placeholder={tr!("Let people know how to post in this forum")} maxLength={FORUM_TOPIC_MAX_LENGTH}
                        showCharacterCount minRows={3.0} error={form.error("topic")} />
                </div>
                <div className={styles::settingsGroup} data-flx="forum.settings.forum-overview-tab.forum-overview-form.div--3">
                    <ForumTagSettings forum={forum.clone()} />
                    <Switch label={tr!("Require people to select tags when posting")} value={require_tag.value} onChange={require_tag.on_change}
                        data-flx="forum.settings.forum-overview-tab.forum-overview-form.switch.change" />
                </div>
                <div className={styles::settingsGroup} data-flx="forum.settings.forum-overview-tab.forum-overview-form.div--4">
                    <SettingsControlRow label={tr!("Default reaction")} description={tr!("Shown on every post so people can react with one click.")}
                        dataFlx="forum.settings.forum-overview-tab.default-reaction-field">
                        <EmojiField value={reaction.value} onChange={reaction.on_change}
                            names={EmojiFieldNames {
                                row: "forum.settings.forum-overview-tab.default-reaction-field.settings-row",
                                popout: "forum.settings.forum-overview-tab.default-reaction-field.popout",
                                focus_ring: "forum.settings.forum-overview-tab.default-reaction-field.focus-ring",
                                button: "forum.settings.forum-overview-tab.default-reaction-field.emoji-picker-button",
                                smiley: "forum.settings.forum-overview-tab.default-reaction-field.smiley-icon",
                                remove: "forum.settings.forum-overview-tab.default-reaction-field.button.change",
                            }} />
                    </SettingsControlRow>
                    <ChoiceRow form={form} field={SORT_ORDER} label={tr!("Default sort order")}
                        options={vec![
                            (forum_sort_order_types::LATEST_ACTIVITY, tr!("Recently active")),
                            (forum_sort_order_types::CREATION_TIME, tr!("Date posted")),
                        ]}
                        dataFlx="forum.settings.forum-overview-tab.forum-overview-form.settings-section"
                        groupFlx="forum.settings.forum-overview-tab.forum-overview-form.radio-group.change" />
                    {match is_media {
                        false => jsx! {
                            <ChoiceRow form={form} field={LAYOUT} label={tr!("Default layout")}
                                options={vec![(forum_layout_types::LIST, tr!("List")), (forum_layout_types::GRID, tr!("Gallery"))]}
                                dataFlx="forum.settings.forum-overview-tab.forum-overview-form.settings-section--2"
                                groupFlx="forum.settings.forum-overview-tab.forum-overview-form.radio-group.change--2" />
                        },
                        true => jsx! {
                            <Switch label={tr!("Hide media download options")}
                                description={tr!("Hides the download, open in browser and copy buttons on images and videos in this channel.")}
                                value={hide_media_download.value} onChange={hide_media_download.on_change}
                                data-flx="forum.settings.forum-overview-tab.forum-overview-form.switch.change--2" />
                        },
                    }}
                </div>
                <div className={styles::settingsGroup} data-flx="forum.settings.forum-overview-tab.forum-overview-form.div--5">
                    <SlowmodeControl form={form} field={SLOWMODE} label={tr!("Slowmode for creating posts")} />
                    <ChoiceRow form={form} field={AUTO_ARCHIVE} label={tr!("Default hide after inactivity")}
                        description={tr!("New threads will stop showing in the channel list after this period of inactivity.")}
                        options={vec![(60, tr!("1 hour")), (1440, tr!("24 hours")), (4320, tr!("3 days")), (10080, tr!("1 week"))]}
                        dataFlx="threads.thread-defaults-section.auto-archive" groupFlx="threads.thread-defaults-section.radio-group" />
                    <SlowmodeControl form={form} field={THREAD_SLOWMODE} label={tr!("Default thread slowmode")} />
                </div>
                <div className={styles::settingsGroup} data-flx="forum.settings.forum-overview-tab.forum-overview-form.div--6">
                    <AgeRestrictionSection form={form} channel={forum.clone()} />
                </div>
                <div className={styles::settingsGroup} data-flx="forum.settings.forum-overview-tab.forum-overview-form.div--content-warning">
                    <ContentWarningSection form={form} channel={forum} />
                </div>
            </Form>
        </div>
    }
}

#[component]
pub fn ChannelOverviewTabForType(channel_id: Id) -> Node {
    let forum = channels().get_channel(channel_id).filter(|channel| {
        channel.is_thread_only() && thread_guilds().is_active(channel.guild_id) && permission().can(Permissions::MANAGE_CHANNELS, &**channel)
    });
    match forum {
        Some(forum) => jsx! { <ForumOverviewForm key={channel_id} forum={forum} /> },
        None => jsx! { <ChannelOverviewTab channelId={channel_id} /> },
    }
}
