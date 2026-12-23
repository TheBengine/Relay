// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useTextareaExpressionHandlers.ts

//! What is picked elsewhere: a GIF, a sticker, saved media, a person to mention.

use super::use_message_submission::OutgoingMessage;
use crate::components::channel_stickers_area::message_sticker;
use base::Id;
use editor::composer::textarea_segment_manager::{MentionSegmentType, TextareaSegmentManager};
use editor::core::wide::Wide;
use state::component_bus::{self as bus, FavoriteMemeSelect, GifSelect};
use state::expressions::gif_slug_utils::{build_share_url, resolve_share_url};
use state::expressions::guild_sticker::GuildSticker;
use state::messaging::composer_key::ComposerKey;
use state::messaging::uploading_attachment::{UploadingAttachment, UploadingAttachmentDescriptor};
use state::threads::active_composer::active_composer;
use state::user::nickname_utils::format_user_tag_for_streamer_mode;
use state::users;
use std::rc::Rc;
use view::prelude::*;

#[derive(Clone)]
pub struct ExpressionTarget {
    pub value: State<Wide>,
    pub previous_value: Ref<Wide>,
    pub segment_manager: Ref<TextareaSegmentManager>,
    pub key: ComposerKey,
    pub enabled: bool,
}

impl ExpressionTarget {
    fn accepts(&self) -> bool {
        self.enabled && active_composer().accepts(&self.key)
    }

    fn write(&self, text: Wide) {
        self.previous_value.set(text.clone());
        self.value.set(text);
    }

    fn append_text(&self, text: &str) {
        let before = self.previous_value.get();
        let space = if before.is_empty() { "" } else { " " };
        self.write(before.concat(&format!("{space}{text} ").into()));
    }

    fn insert_mention(&self, user_id: Id) {
        let Some(user) = users().get_user(user_id) else { return };
        let mut text = self.previous_value.get();
        if !text.is_empty() && !text.ends_with(" ") {
            text = text.concat(&" ".into());
        }
        let display = Wide::from(format!("@{}", format_user_tag_for_streamer_mode(&user)));
        let actual = Wide::from(format!("<@{user_id}>"));
        let mut next = Wide::default();
        self.segment_manager.update(|manager| {
            next = manager.insert_segment(&text, text.len(), &display, &actual, MentionSegmentType::User, user_id.to_string().into());
        });
        self.write(next);
    }
}

fn is_api_attachment_url(url: &str) -> bool {
    let config = state::runtime_config().get_snapshot();
    if config.features.proxy_attachments_through_api != Some(true) {
        return false;
    }
    let Some(path) = url.strip_prefix(config.api_endpoint.trim_end_matches('/')) else { return false };
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let mut parts = path.trim_start_matches('/').split('/').peekable();
    parts.next_if(|part| part.strip_prefix('v').is_some_and(|version| version.bytes().all(|b| b.is_ascii_digit())));
    parts.next() == Some("channels")
        && parts.next().and_then(Id::parse).is_some()
        && parts.next() == Some("attachments")
        && parts.next().and_then(Id::parse).is_some()
        && parts.next().is_some_and(|name| !name.is_empty())
}

/// `send`: `use_message_submission`.
pub fn use_textarea_expression_handlers(target: ExpressionTarget, send: Callback<OutgoingMessage, bool>) {
    let send = move |outgoing| {
        send.call(OutgoingMessage { beside_the_draft: true, ..outgoing });
    };
    let send_or_append = with!((send, target) move |url: &Str, auto_send: bool| {
        if auto_send {
            send(OutgoingMessage { content: url.clone(), ..Default::default() });
        } else {
            target.append_text(url);
        }
    });
    let on_gif = use_latest(with!((send_or_append, target) move |gif: GifSelect| {
        if target.accepts() {
            let GifSelect { gif, auto_send } = gif;
            send_or_append(&resolve_share_url(&gif.provider, &gif.url, Some(&gif.slug)), auto_send);
        }
    }));
    let on_sticker = use_latest(with!((send, target) move |sticker: Rc<GuildSticker>| {
        if target.accepts() {
            send(OutgoingMessage { stickers: vec![message_sticker(&sticker.to_wire())], ..Default::default() });
        }
    }));
    let on_meme = use_latest(with!((target) move |FavoriteMemeSelect { meme, auto_send }: FavoriteMemeSelect| {
        if !target.accepts() {
            return;
        }
        let slug = meme.gif_provider.value().zip(meme.gif_slug.value());
        if let Some(url) = slug.and_then(|(provider, slug)| build_share_url(provider, slug)) {
            return send_or_append(&url, auto_send);
        }
        if !auto_send && !is_api_attachment_url(&meme.url) {
            return target.append_text(&meme.url);
        }
        let uploading = UploadingAttachment::from_descriptor(UploadingAttachmentDescriptor {
            filename: meme.filename.clone(),
            title: Some(meme.name.clone()),
            size: meme.size as f64,
            content_type: Some(meme.content_type.clone()),
        });
        send(OutgoingMessage { attachments: vec![uploading], favorite_meme_id: Some(meme.id), ..Default::default() });
    }));
    let on_mention = use_latest(move |user_id: Id| {
        if target.accepts() {
            rx::untracked(|| target.insert_mention(user_id));
        }
    });
    use_effect((), move || {
        let listening = (
            bus::GIF_SELECT.subscribe(move |gif| on_gif.call(gif)),
            bus::STICKER_SELECT.subscribe(move |sticker| on_sticker.call(sticker)),
            bus::FAVORITE_MEME_SELECT.subscribe(move |meme| on_meme.call(meme)),
            bus::INSERT_MENTION.subscribe(move |user| on_mention.call(user)),
        );
        move || drop(listening)
    });
}
