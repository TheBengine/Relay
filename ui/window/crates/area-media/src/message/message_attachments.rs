// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/{MessageAttachments,MessageAttachmentStateUtils}.ts(x). Gifts are left
// out: Relay has none.

use super::forwarded_message::ForwardedMessageContent;
use super::sticker_item::stickers;
use crate::attachments::attachment::Attachment;
use crate::attachments::attachment_mosaic::AttachmentMosaic;
use crate::attachments::attachment_utils::is_media_attachment;
use crate::embeds::channel_embed::Embed;
use crate::embeds::channel_embed_shared::EmbedList;
use crate::place::{MediaPlace, MessageMedia, MESSAGE_MEDIA};
use base::wire;
use state::messaging::message_reactions::message_reactions;
use state::slots::{MessageAttachments as Shown, MessageReactionsShown, MESSAGE_REACTIONS, MESSAGE_THREAD_CHIP};
use state::user_settings;
use std::rc::Rc;
use view::prelude::*;

/// The pictures together, then every other file.
pub(super) fn files(attachments: &Rc<[wire::Attachment]>, place: &MediaPlace) -> Node {
    let is_media = |one: &&wire::Attachment| is_media_attachment(one) && one.url.value().is_some_and(|url| !url.is_empty());
    let media: Rc<[wire::Attachment]> = attachments.iter().filter(is_media).cloned().collect();
    let in_mosaic = !media.is_empty() && user_settings().inline_attachment_media();
    let one = |attachment: &wire::Attachment| jsx! {
        <Attachment
            key={attachment.id.to_string()}
            attachment={attachment.clone()}
            place={place.clone()}
            renderInMosaic={in_mosaic}
        />
    };
    jsx! {
        <>
            {in_mosaic.then(|| jsx! { <AttachmentMosaic attachments={media} place={place.clone()} /> })}
            {attachments.iter().map(one).collect::<Vec<Node>>()}
        </>
    }
}

pub(super) fn previews(embeds: &Rc<[wire::Embed]>, content: &Str, place: &MediaPlace) -> Vec<Node> {
    let one = |(index, embed): (usize, &wire::Embed)| {
        let list = EmbedList { embeds: embeds.clone(), index, content: content.clone() };
        let place = MediaPlace { embed_index: Some(index), ..place.clone() };
        jsx! { <Embed key={format!("{}-{index}", embed.id.cloned().unwrap_or_default())} list={list} place={place} /> }
    };
    embeds.iter().enumerate().map(one).collect()
}

/// Everything of a message below its text.
#[component]
pub fn MessageAttachments(
    message: Rc<state::Message>,
    channel: Option<Rc<state::Channel>>,
    handle_delete: Option<Callback<bool>>,
    on_popout_toggle: Option<Callback<bool>>,
    is_preview: bool,
    suppress_message_actions: bool,
) -> Node {
    let has_reactions = !message_reactions().get_message_reactions(message.id).is_empty();
    let settings = user_settings();
    let place = MediaPlace {
        message: Some(message.clone()),
        is_preview,
        on_delete: handle_delete.clone(),
        ..MediaPlace::default()
    };
    let forwarded = message.message_snapshots.as_ref().and_then(|snapshots| snapshots.first().cloned());
    let shows_embeds = settings.render_embeds() && !message.suppress_embeds();
    let reactions = || MESSAGE_REACTIONS.call(MessageReactionsShown {
        message: message.clone(),
        is_preview: is_preview || suppress_message_actions,
        on_popout_toggle: on_popout_toggle.clone(),
    });
    let content = jsx! {
        <>
            {forwarded.map(|snapshot| jsx! {
                <ForwardedMessageContent message={message.clone()} snapshot={snapshot} onDelete={handle_delete.clone()} />
            })}
            {stickers(
                &message.sticker_items,
                &message,
                channel.as_ref(),
                handle_delete.as_ref(),
                "channel.message-attachments.stickers-container",
            )}
            {files(&message.attachments, &place)}
            {shows_embeds.then(|| previews(&message.embeds, &message.content, &place))}
            {(settings.render_reactions() && has_reactions).then(reactions)}
            {(!is_preview).then(|| MESSAGE_THREAD_CHIP.call(message.clone()))}
        </>
    };
    MESSAGE_MEDIA.provide(MessageMedia { channel, handle_delete, on_popout_toggle }, content)
}

pub fn message_attachments(shown: Shown) -> Node {
    jsx! {
        <MessageAttachments
            message={shown.message}
            channel={shown.channel}
            handleDelete={shown.handle_delete}
            onPopoutToggle={shown.on_popout_toggle}
            isPreview={shown.is_preview}
            suppressMessageActions={shown.suppress_message_actions}
        />
    }
}
