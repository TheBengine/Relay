// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/Attachment.tsx. Relay's server gives no picture of
// the sound of a voice message, so such a message is a recording like any other, as in the source.

use super::attachment_file::AttachmentFile;
use super::attachment_single_media::picture_in_size;
use super::attachment_utils::{is_media_attachment, is_type, natural_size};
use super::{is_explicit, is_spoiler, wrap_spoiler};
use crate::media::embed_audio::EmbedAudio;
use crate::media::embed_gif::EmbedGif;
use crate::media::embed_image::EmbedImage;
use crate::media::embed_video::EmbedVideo;
use crate::messaging::media_dimension_config::{is_useful_visual_media_size, ATTACHMENT_DIMENSIONS};
use crate::messaging::media_viewer_item_utils::{determine_media_type, proxy_url_of, url_of, MediaKind};
use crate::place::MediaPlace;
use base::wire;
use css::{Attachment as styles, Message as message_styles, SpoilerOverlay as spoiler_styles};
use markdown::render::use_spoiler_state;
use state::messaging::media_proxy_utils::build_animated_image_proxy_url;
use state::messaging::uploading_attachment::UploadingAttachment;
use state::slots::{MessageUpload, MESSAGE_UPLOAD_PROGRESS};
use state::user_settings;
use std::rc::Rc;
use ui::utils::dimension_utils::MediaDimensions;
use ui::FocusRing;
use view::prelude::*;

/// A file, a recording, or a picture that does not stand with the others.
#[component]
pub fn Attachment(attachment: wire::Attachment, place: MediaPlace, render_in_mosaic: bool) -> Node {
    let is_spoiler = is_spoiler(&attachment);
    let spoiler = use_spoiler_state(is_spoiler, place.channel_id(), Rc::default());
    if let Some(message) = place.message.clone().filter(|_| UploadingAttachment::is(&attachment)) {
        let progress = MESSAGE_UPLOAD_PROGRESS.call(MessageUpload { message, attachment });
        return wrap_spoiler(is_spoiler, &spoiler, None, progress);
    }
    let with_footnote = |content: Node| jsx! {
        <div className={styles::attachmentWrapper} data-flx="channel.embeds.attachments.attachment.render-with-footnote.attachment-wrapper">
            {content}
        </div>
    };
    let ringed = |content: Node| jsx! {
        <FocusRing within={true} ringClassName={Str::from(message_styles::mediaFocusRing)}>{content}</FocusRing>
    };
    let file = || jsx! { <AttachmentFile attachment={attachment.clone()} place={place.clone()} spoilerHidden={spoiler.hidden} /> };
    if attachment.url.value().is_none_or(|url| url.is_empty()) {
        return with_footnote(wrap_spoiler(is_spoiler, &spoiler, None, file()));
    }
    if render_in_mosaic && is_media_attachment(&attachment) {
        return Node::default();
    }
    let is_visual = is_type(&attachment, "image/") || is_type(&attachment, "video/");
    let natural = natural_size(&attachment);
    let none = MediaDimensions { width: 0.0, height: 0.0 };
    let too_small = is_visual && !is_useful_visual_media_size(natural.unwrap_or(none), ATTACHMENT_DIMENSIONS);
    if is_visual && (too_small || !user_settings().inline_attachment_media()) {
        return with_footnote(wrap_spoiler(is_spoiler, &spoiler, None, ringed(file())));
    }
    let media_place = MediaPlace {
        attachment_id: Some(attachment.id),
        content_hash: attachment.content_hash.cloned(),
        nsfw: is_explicit(&attachment),
        ..place.clone()
    };
    let wrapper = |name: &str, content: Node| ringed(jsx! {
        <div className={styles::attachmentWrapper} data-flx={format!("channel.embeds.attachments.attachment.{name}.attachment-wrapper")}>
            {content}
        </div>
    });
    let title = attachment.title.cloned().filter(|title| !title.is_empty());
    if is_type(&attachment, "audio/") {
        let audio = jsx! {
            <EmbedAudio
                src={proxy_url_of(&attachment)}
                title={title.or(Some(attachment.filename.clone()))}
                duration={attachment.duration.cloned()}
                embedUrl={url_of(&attachment)}
                place={media_place}
            />
        };
        let content = jsx! {
            <div data-flx="channel.embeds.attachments.attachment.expired-content">{None::<Node>}{wrapper("audio-attachment", audio)}</div>
        };
        return with_footnote(wrap_spoiler(is_spoiler, &spoiler, None, content));
    }
    let Some(natural) = natural else {
        return with_footnote(wrap_spoiler(is_spoiler, &spoiler, None, ringed(file())));
    };
    let placeholder = attachment.placeholder.cloned();
    let alt = attachment.description.cloned();
    let (mark, class, content) = match determine_media_type(&attachment) {
        MediaKind::Gif if is_type(&attachment, "image/") => ("--2", Some(spoiler_styles::media), ringed(jsx! {
            <EmbedGif
                embedUrl={url_of(&attachment)}
                proxyUrl={build_animated_image_proxy_url(&proxy_url_of(&attachment), None, None)}
                natural={natural}
                placeholder={placeholder}
                alt={alt}
                place={media_place}
            />
        })),
        _ if is_type(&attachment, "image/") => {
            let (src, size) = picture_in_size(&attachment, natural);
            ("--2", Some(spoiler_styles::media), wrapper("attachment-media", jsx! {
                <EmbedImage
                    src={src}
                    originalSrc={url_of(&attachment)}
                    natural={natural}
                    size={size}
                    placeholder={placeholder}
                    constrain={true}
                    alt={alt}
                    place={media_place}
                />
            }))
        }
        MediaKind::Video | MediaKind::Gifv => ("--3", Some(spoiler_styles::media), wrapper("video-attachment", jsx! {
            <EmbedVideo
                src={proxy_url_of(&attachment)}
                embedUrl={url_of(&attachment)}
                natural={Some(natural)}
                bounds={Some(ATTACHMENT_DIMENSIONS)}
                placeholder={placeholder}
                title={title}
                alt={alt}
                duration={attachment.duration.cloned()}
                place={media_place}
            />
        })),
        _ => ("--4", None, ringed(file())),
    };
    let content = jsx! {
        <div data-flx={format!("channel.embeds.attachments.attachment.expired-content{mark}")}>{None::<Node>}{content}</div>
    };
    with_footnote(wrap_spoiler(is_spoiler, &spoiler, class, content))
}
