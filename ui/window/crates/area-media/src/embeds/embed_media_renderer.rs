// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/channel_embed/EmbedMediaRenderer.tsx

use super::channel_embed_shared::{ValidMedia, THUMBNAIL_SIZE};
use crate::media::embed_gif::EmbedGif;
use crate::media::embed_image::EmbedImage;
use crate::media::embed_video::EmbedVideo;
use crate::messaging::media_dimension_config::{round, EMBED_DIMENSIONS};
use crate::place::MediaPlace;
use base::wire::Embed;
use css::Message as message_styles;
use state::messaging::media_proxy_utils::{build_media_proxy_url, MediaProxyOptions};
use ui::utils::dimension_utils::MediaDimensions;
use ui::FocusRing;
use view::prelude::*;

pub fn in_focus_ring(content: Node) -> Node {
    jsx! { <FocusRing within={true} ringClassName={Str::from(message_styles::mediaFocusRing)}>{content}</FocusRing> }
}

pub fn embed_video(video: &ValidMedia, src: Str, embed: &Embed, place: &MediaPlace) -> Node {
    in_focus_ring(jsx! {
        <EmbedVideo
            src={src}
            embedUrl={embed.url.cloned().unwrap_or_default()}
            natural={Some(video.natural)}
            bounds={Some(EMBED_DIMENSIONS)}
            placeholder={video.media.placeholder.cloned()}
            title={embed.title.cloned()}
            alt={video.media.description.cloned()}
            duration={video.media.duration.cloned()}
            place={video.place(place)}
        />
    })
}

pub fn embed_gif(media: &ValidMedia, proxy_url: Str, embed: &Embed, place: &MediaPlace) -> Node {
    in_focus_ring(jsx! {
        <EmbedGif
            embedUrl={media.url.clone()}
            proxyUrl={proxy_url}
            natural={media.natural}
            placeholder={media.media.placeholder.cloned()}
            alt={media.media.description.cloned().or_else(|| embed.description.cloned())}
            place={media.place(place)}
        />
    })
}

/// The picture or video of a preview with words.
pub fn embed_media(embed: &Embed, place: &MediaPlace) -> Node {
    if let Some(video) = ValidMedia::of(&embed.video) {
        return embed_video(&video, build_media_proxy_url(&video.proxy_url, MediaProxyOptions::default()), embed, place);
    }
    let image = ValidMedia::of(&embed.image);
    // As in the source, only the first of the two is told that it stands somewhere else.
    let place = MediaPlace { is_preview: place.is_preview && image.is_some(), ..place.clone() };
    let Some(media) = image.or_else(|| ValidMedia::of(&embed.thumbnail)) else { return Node::default() };
    if media.is_gif() {
        return embed_gif(&media, media.proxy_url.clone(), embed, &place);
    }
    let size = media.size();
    let (src, animated) = media.image_source(size);
    in_focus_ring(jsx! {
        <EmbedImage
            src={src}
            originalSrc={media.url.clone()}
            natural={media.natural}
            size={size}
            placeholder={media.media.placeholder.cloned()}
            constrain={true}
            animated={animated}
            alt={media.media.description.cloned()}
            place={media.place(&place)}
        />
    })
}

/// The small picture beside the words.
pub fn inline_thumbnail(thumbnail: &ValidMedia, place: &MediaPlace) -> Node {
    let width = THUMBNAIL_SIZE.min(round(THUMBNAIL_SIZE * thumbnail.natural.width / thumbnail.natural.height));
    let size = MediaDimensions { width, height: THUMBNAIL_SIZE };
    let (src, animated) = thumbnail.image_source(size);
    in_focus_ring(jsx! {
        <EmbedImage
            src={src}
            originalSrc={thumbnail.url.clone()}
            natural={thumbnail.natural}
            size={size}
            placeholder={thumbnail.media.placeholder.cloned()}
            constrain={true}
            isInline={true}
            animated={animated}
            alt={thumbnail.media.description.cloned()}
            place={thumbnail.place(place)}
        />
    })
}
