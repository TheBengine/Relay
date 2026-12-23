// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/commands/ForumCommands.ts

use crate::emoji::sent_expression_usage::{record_sent_expression_usage, SentExpressions};
use crate::app::endpoints;
use crate::messaging::message_queue::multipart;
use crate::messaging::message_request_utils::normalize_message_content;
use crate::messaging::send_error::SendError;
use crate::messaging::upload::cloud_upload;
use crate::{channel_threads, channels, forum_posts, message_queue, thread_guilds, Channel};
use base::constants::thread_constants::channel_flags;
use base::{wire, Id, Str};
use host::http::{self, Error};
use rx::untracked;
use serde::Serialize;
use serde_json::{json, Value};
use std::rc::Rc;

/// `id` is not sent when the tag is made or changed by itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ForumTagInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    pub name: Str,
    pub moderated: bool,
    pub emoji_id: Option<Id>,
    pub emoji_name: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ForumDefaultReaction {
    pub emoji_id: Option<Id>,
    pub emoji_name: Option<Str>,
}

/// What is `None` stays as it is; `Some(None)` takes it away.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ForumChannelPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<Option<Str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_per_user: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_auto_archive_duration: Option<Option<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_thread_rate_limit_per_user: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_reaction_emoji: Option<Option<ForumDefaultReaction>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_sort_order: Option<Option<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_forum_layout: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_tag_setting: Option<Option<Str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available_tags: Option<Vec<ForumTagInput>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForumPostInput {
    pub name: Str,
    pub applied_tags: Vec<Id>,
    pub content: Str,
    pub nonce: Id,
    pub has_attachments: bool,
    pub sticker_ids: Vec<Id>,
}

/// The source throws "Forums are not available in this community".
fn assert_active(channel: &Channel) -> Result<Id, Error> {
    channel.guild_id.filter(|id| untracked(|| thread_guilds().is_active(*id))).ok_or_else(Error::default)
}

fn ingest_channel(wire: Option<wire::Channel>) {
    let Some(wire) = wire else { return };
    match untracked(|| channels().get_channel(wire.id)) {
        Some(existing) => channels().handle_channel_create(&existing.with_updates(&wire).to_wire()),
        None => channels().handle_channel_create(&wire),
    }
}

fn unreadable(error: serde_json::Error) -> SendError {
    SendError::Other(error.to_string().into())
}

async fn send_forum_post(
    forum: &Channel,
    input: &ForumPostInput,
    payload: &Value,
    files: &[crate::messaging::upload::LocalFile],
) -> Result<(wire::Channel, Option<wire::Message>), SendError> {
    let request = http::post(endpoints::channel_threads(forum.id));
    let request = if files.is_empty() {
        request.json(payload)
    } else {
        let nonce = input.nonce;
        request.form(multipart(payload, files)?).on_progress(move |loaded, total| {
            if let Some(total) = total.filter(|total| *total > 0.0) {
                cloud_upload().update_sending_progress(nonce, loaded / total * 100.0);
            }
        })
    };
    let mut answer: Value = request.send().await?;
    let message = answer.as_object_mut().and_then(|answer| answer.remove("message")).filter(|message| !message.is_null());
    let message = message.map(serde_json::from_value).transpose().map_err(unreadable)?;
    Ok((serde_json::from_value(answer).map_err(unreadable)?, message))
}

/// `Ok(None)`: it was not sent; the person has been told, or gave it up.
pub async fn create_forum_post(forum: &Channel, input: ForumPostInput) -> Result<Option<Rc<Channel>>, SendError> {
    assert_active(forum)?;
    let prepared = if input.has_attachments {
        match message_queue().prepare_attachments_for_send(forum.id, input.nonce, None).await {
            Some(prepared) => prepared,
            None => return Ok(None),
        }
    } else {
        Default::default()
    };
    let guild_id = assert_active(forum)?;
    let normalized = normalize_message_content(&input.content);
    let mut message = json!({ "content": normalized.content });
    if normalized.flags != 0 {
        message["flags"] = json!(normalized.flags);
    }
    if !prepared.attachments.is_empty() {
        message["attachments"] = json!(prepared.attachments);
    }
    if !input.sticker_ids.is_empty() {
        message["sticker_ids"] = json!(input.sticker_ids);
    }
    let mut payload = json!({ "name": input.name, "message": message });
    if let Some(duration) = forum.default_auto_archive_duration() {
        payload["auto_archive_duration"] = json!(duration);
    }
    if !input.applied_tags.is_empty() {
        payload["applied_tags"] = json!(input.applied_tags);
    }
    match send_forum_post(forum, &input, &payload, &prepared.files).await {
        Ok((wire, first_message)) => {
            if input.has_attachments {
                cloud_upload().remove_message_upload(input.nonce);
            }
            let sent = SentExpressions { content: input.content.clone(), sticker_ids: input.sticker_ids.clone(), favorite_meme_id: None };
            record_sent_expression_usage(forum.id, &sent);
            if let Some(first_message) = &first_message {
                forum_posts().set_first_message(first_message);
            }
            Ok(channel_threads().upsert(&wire, Some(guild_id), false))
        }
        Err(error) => {
            if input.has_attachments {
                cloud_upload().restore_attachments_to_textarea(input.nonce);
            }
            Err(error)
        }
    }
}

pub async fn update_forum_channel(forum: &Channel, patch: &ForumChannelPatch) -> Result<(), Error> {
    assert_active(forum)?;
    ingest_channel(http::patch(endpoints::channel(forum.id)).json(patch).send().await?);
    Ok(())
}

pub async fn create_forum_tag(forum: &Channel, tag: ForumTagInput) -> Result<(), Error> {
    assert_active(forum)?;
    let body = ForumTagInput { id: None, ..tag };
    ingest_channel(http::post(endpoints::channel_tags(forum.id)).json(&body).send().await?);
    Ok(())
}

pub async fn update_forum_tag(forum: &Channel, tag_id: Id, tag: ForumTagInput) -> Result<(), Error> {
    assert_active(forum)?;
    let body = ForumTagInput { id: None, ..tag };
    ingest_channel(http::put(endpoints::channel_tag(forum.id, tag_id)).json(&body).send().await?);
    Ok(())
}

pub async fn delete_forum_tag(forum: &Channel, tag_id: Id) -> Result<(), Error> {
    assert_active(forum)?;
    ingest_channel(http::delete(endpoints::channel_tag(forum.id, tag_id)).send().await?);
    Ok(())
}

async fn patch_post(post: &Channel, body: Value) -> Result<(), Error> {
    let guild_id = assert_active(post)?;
    let wire = http::patch(endpoints::channel(post.id)).json(&body).send::<Option<wire::Channel>>().await?;
    if let Some(wire) = wire {
        channel_threads().upsert(&wire, Some(guild_id), false);
    }
    Ok(())
}

pub async fn set_post_pinned(post: &Channel, pinned: bool) -> Result<(), Error> {
    let flags = if pinned { post.flags() | channel_flags::PINNED } else { post.flags() & !channel_flags::PINNED };
    patch_post(post, json!({ "flags": flags })).await
}

pub async fn set_post_tags(post: &Channel, applied_tags: &[Id]) -> Result<(), Error> {
    patch_post(post, json!({ "applied_tags": applied_tags })).await
}
