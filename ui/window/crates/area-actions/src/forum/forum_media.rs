// SPDX-License-Identifier: AGPL-3.0-or-later
// From the pictures of fluxer_app/src/features/forum/components/ForumPostCard.tsx

use base::constants::channel_constants::message_attachment_flags::{CONTAINS_EXPLICIT_MEDIA, IS_SPOILER};
use base::wire::{self, Attachment};
use base::{Id, Str};
use markdown::render::spoilers_auto_reveal;
use shared::messaging::attachment_urls::fresh_when_ready;
use state::{relationships, slots, user_settings};

pub fn is_visual_attachment(attachment: &Attachment, show_spoilers: bool) -> bool {
    let kind = attachment.content_type.value().map(|kind| &**kind).unwrap_or_default();
    (kind.starts_with("image/") || kind.starts_with("video/"))
        && (show_spoilers || attachment.flags & IS_SPOILER == 0)
        && attachment.nsfw.value() != Some(&true)
        && attachment.flags & CONTAINS_EXPLICIT_MEDIA == 0
        && attachment.expired.value() != Some(&true)
}

pub fn shows_spoilers(post_id: Id) -> bool {
    spoilers_auto_reveal(user_settings().render_spoilers(), Some(post_id))
}

pub struct FirstMedia {
    pub attachment: Attachment,
    pub src: Str,
    pub is_video: bool,
}

pub fn first_media(message: Option<&wire::Message>, post_id: Id, show_spoilers: bool) -> Option<FirstMedia> {
    let message = message?;
    if relationships().is_blocked(message.author.value()?.id) || slots::SENSITIVE_MEDIA_HIDDEN.call(post_id) {
        return None;
    }
    let attachment = message.attachments.value()?.iter().find(|file| is_visual_attachment(file, show_spoilers))?;
    let source = attachment.proxy_url.value().or_else(|| attachment.url.value())?;
    let src = fresh_when_ready(source, false)?;
    let is_video = attachment.content_type.value().is_some_and(|kind| kind.starts_with("video/"));
    Some(FirstMedia { attachment: attachment.clone(), src, is_video })
}
