// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/AttachmentSingleMedia.tsx

use super::attachment_utils::natural_size;
use super::{is_explicit, is_spoiler, wrap_spoiler};
use crate::media::embed_gif::EmbedGif;
use crate::media::embed_image::EmbedImage;
use crate::media::embed_video::EmbedVideo;
use crate::messaging::media_dimension_config::{resolve_proxy_request_size, ATTACHMENT_DIMENSIONS};
use crate::messaging::media_viewer_item_utils::{determine_media_type, proxy_url_of, url_of, MediaKind};
use crate::place::MediaPlace;
use base::wire::Attachment;
use css::{AttachmentSingleMedia as styles, SpoilerOverlay as spoiler_styles};
use markdown::render::use_spoiler_state;
use state::messaging::media_proxy_utils::{build_animated_image_proxy_url, build_media_proxy_url, MediaProxyOptions};
use std::rc::Rc;
use ui::theme::rem_from_px;
use ui::utils::dimension_utils::{contain_media, MediaDimensions};
use view::prelude::*;

/// `--attachment-media-max-height` and `-width` for what stands inside.
pub fn media_constraint_style() -> Style {
    style! {
        "--attachment-media-max-height" => rem_from_px(ATTACHMENT_DIMENSIONS.height),
        "--attachment-media-max-width" => rem_from_px(ATTACHMENT_DIMENSIONS.width),
    }
}

/// The address of a picture in the size it is shown in, and that size.
pub fn picture_in_size(attachment: &Attachment, natural: MediaDimensions) -> (Str, MediaDimensions) {
    let (shown, _) = contain_media(natural, ATTACHMENT_DIMENSIONS.width, ATTACHMENT_DIMENSIONS.height, true);
    let asked = resolve_proxy_request_size(shown, natural);
    let options = MediaProxyOptions {
        format: Some("webp"),
        width: asked.map(|size| size.width),
        height: asked.map(|size| size.height),
        ..MediaProxyOptions::default()
    };
    (build_media_proxy_url(&proxy_url_of(attachment), options), shown)
}

#[component]
pub fn AttachmentSingleMedia(media_attachments: Rc<[Attachment]>, place: MediaPlace) -> Node {
    let Some(attachment) = media_attachments.first().cloned() else { return Node::default() };
    let spoiler = use_spoiler_state(is_spoiler(&attachment), place.channel_id(), Rc::default());
    let natural = natural_size(&attachment).unwrap_or(MediaDimensions { width: 1.0, height: 1.0 });
    let place = MediaPlace {
        attachment_id: Some(attachment.id),
        content_hash: attachment.content_hash.cloned(),
        nsfw: is_explicit(&attachment),
        ..place
    };
    let placeholder = attachment.placeholder.cloned();
    let alt = attachment.description.cloned();
    let (url, proxy_url) = (url_of(&attachment), proxy_url_of(&attachment));
    let (mark, media) = match determine_media_type(&attachment) {
        MediaKind::Video | MediaKind::Gifv => ("--2", jsx! {
            <EmbedVideo
                src={proxy_url}
                embedUrl={url}
                natural={Some(natural)}
                bounds={Some(ATTACHMENT_DIMENSIONS)}
                placeholder={placeholder}
                title={attachment.title.cloned().filter(|title| !title.is_empty()).or(Some(attachment.filename.clone()))}
                alt={alt}
                duration={attachment.duration.cloned()}
                place={place}
            />
        }),
        MediaKind::Gif => ("--3", jsx! {
            <EmbedGif
                embedUrl={url}
                proxyUrl={build_animated_image_proxy_url(&proxy_url, None, None)}
                natural={natural}
                placeholder={placeholder}
                alt={alt}
                place={place}
            />
        }),
        _ => {
            let (src, size) = picture_in_size(&attachment, natural);
            ("--4", jsx! {
                <EmbedImage
                    src={src}
                    originalSrc={url}
                    natural={natural}
                    size={size}
                    placeholder={placeholder}
                    constrain={true}
                    alt={alt}
                    place={place}
                    mediaAttachments={media_attachments}
                />
            })
        }
    };
    let flx = |name: &str| Str::from(format!("channel.embeds.attachments.attachment-single-media.{name}{mark}"));
    let content = jsx! {
        <div className={styles::relativeWrapper} style={media_constraint_style()} data-flx={flx("relative-wrapper")}>
            <div className={styles::singleMediaContainer} data-flx={flx("single-media-container")}>{media}</div>
        </div>
    };
    wrap_spoiler(is_spoiler(&attachment), &spoiler, Some(spoiler_styles::media), content)
}
