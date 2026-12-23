// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/channel_overview_tab/shared.ts

use base::constants::thread_constants::DEFAULT_THREAD_AUTO_ARCHIVE_DURATION;
use base::Id;
use serde_json::{Map, Value};
use state::forum::forum_channel_utils::{
    get_default_layout, get_default_reaction, get_default_sort_order, hides_media_downloads, is_tag_required,
};
use state::Channel;
use ui::components::form::{Field, FormHandle};
use ui::field;
use ui::state::{unsaved_changes, TabData};
use view::prelude::*;

pub const CHANNEL_OVERVIEW_TAB_ID: &str = "overview";
pub const MAX_TOPIC_LENGTH: i32 = 1024;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForumEmojiRef {
    pub emoji_id: Option<Id>,
    pub emoji_name: Option<Str>,
}

/// What the page can change. Kinds of channel that lack a setting neither show nor send it.
#[derive(Clone, Default, PartialEq)]
pub struct FormInputs {
    pub name: String,
    pub topic: String,
    pub url: String,
    pub slowmode: u32,
    pub nsfw_override: Option<bool>,
    pub content_warning_level: u32,
    pub content_warning_text: String,
    pub default_auto_archive_duration: u32,
    pub default_thread_rate_limit_per_user: u32,
    pub default_reaction: Option<ForumEmojiRef>,
    pub default_sort_order: u32,
    pub default_forum_layout: u32,
    pub require_tag: bool,
    pub hide_media_download: bool,
}

pub fn remote_values_for(channel: &Channel) -> FormInputs {
    let text = |text: &Option<Str>| text.as_deref().unwrap_or_default().to_owned();
    FormInputs {
        name: text(&channel.name),
        topic: text(&channel.topic),
        url: text(&channel.url),
        slowmode: channel.rate_limit_per_user,
        nsfw_override: channel.nsfw_override,
        content_warning_level: channel.content_warning_level,
        content_warning_text: text(&channel.content_warning_text),
        default_auto_archive_duration: channel.default_auto_archive_duration().unwrap_or(DEFAULT_THREAD_AUTO_ARCHIVE_DURATION),
        default_thread_rate_limit_per_user: channel.default_thread_rate_limit_per_user(),
        default_reaction: get_default_reaction(channel).map(|reaction| ForumEmojiRef {
            emoji_id: reaction.emoji_id.cloned(),
            emoji_name: reaction.emoji_name.cloned(),
        }),
        default_sort_order: get_default_sort_order(channel),
        default_forum_layout: get_default_layout(channel),
        require_tag: is_tag_required(channel),
        hide_media_download: hides_media_downloads(channel),
    }
}

/// The slow mode of the channel itself; a forum also has one for its posts.
pub const SLOWMODE: Field<FormInputs, u32> = field!(slowmode);

/// The body of a request, put together one setting at a time.
#[derive(Default)]
pub struct Patch(pub Map<String, Value>);
impl Patch {
    pub fn set(&mut self, name: &str, value: impl Into<Value>) {
        self.0.insert(name.into(), value.into());
    }
}

/// Text without anything in it is taken away.
pub fn some_text(text: &str) -> Option<&str> {
    Some(text).filter(|text| !text.trim().is_empty())
}

/// The window asks before it leaves the page while something is not saved.
pub fn use_unsaved_overview(form: FormHandle<FormInputs>, on_reset: Callback, on_save: Callback) {
    let is_dirty = form.is_dirty();
    use_effect(is_dirty, move || unsaved_changes().set_unsaved_changes(CHANNEL_OVERVIEW_TAB_ID, is_dirty));
    let is_submitting = form.is_submitting();
    let on_save = use_latest(move |()| on_save.run());
    use_effect(is_submitting, move || {
        let data = TabData { on_reset: Some(on_reset), on_save: Some(on_save), is_submitting, ..Default::default() };
        unsaved_changes().set_tab_data(CHANNEL_OVERVIEW_TAB_ID, data);
    });
    use_effect((), || || unsaved_changes().clear_unsaved_changes(CHANNEL_OVERVIEW_TAB_ID));
}
