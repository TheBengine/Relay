// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/ChannelEmbed.tsx. Relay offers no hiding of previews
// (`relayOffers('hide_previews')`), so the button for it is left out.

use super::channel_embed_shared::{has_rich_embed_content, is_duplicate_embed, EmbedList, ValidMedia};
use super::embed_media_renderer::{embed_gif, embed_video, in_focus_ring};
use super::rich_embed::RichEmbed;
use crate::attachments::wrap_spoiler;
use crate::media::embed_audio::EmbedAudio;
use crate::media::embed_image::EmbedImage;
use crate::place::MediaPlace;
use base::constants::channel_constants::message_embed_types::{AUDIO, IMAGE, VIDEO};
use base::wire::Embed as EmbedData;
use css::ChannelEmbed as styles;
use markdown::render::use_spoiler_state;
use markdown::text::media_urls::get_embed_spoiler_urls;
use shared::messaging::message_copy_text_utils::{build_message_embed_copy_text, CopyContext, OmittedUrls};
use state::messaging::media_proxy_utils::build_animated_image_proxy_url;
use std::rc::Rc;
use view::prelude::*;

/// What a preview without words shows.
fn media_only(embed: &EmbedData, place: &MediaPlace) -> Option<Node> {
    if embed.r#type == AUDIO {
        let audio = embed.audio.value();
        if let Some((audio, src)) = audio.and_then(|audio| Some((audio, audio.proxy_url.cloned()?))) {
            let place = MediaPlace { content_hash: audio.content_hash.cloned(), ..place.clone() };
            return Some(in_focus_ring(jsx! {
                <EmbedAudio
                    src={src}
                    embedUrl={embed.url.cloned().unwrap_or_default()}
                    title={embed.title.cloned()}
                    duration={audio.duration.cloned()}
                    place={place}
                />
            }));
        }
    }
    // The source tells only a recording that it stands somewhere else.
    let place = MediaPlace { is_preview: false, ..place.clone() };
    if embed.r#type == VIDEO {
        if let Some(video) = ValidMedia::of(&embed.video) {
            return Some(embed_video(&video, video.proxy_url.clone(), embed, &place));
        }
    }
    let media = ValidMedia::of(&embed.thumbnail)?;
    if embed.r#type == IMAGE && media.is_animated() {
        let moving = build_animated_image_proxy_url(&media.proxy_url, None, None);
        return Some(embed_gif(&media, moving, embed, &place));
    }
    if media.is_gif() {
        return Some(embed_gif(&media, media.proxy_url.clone(), embed, &place));
    }
    let size = media.size();
    Some(in_focus_ring(jsx! {
        <EmbedImage
            src={media.optimized_url(size)}
            originalSrc={media.url.clone()}
            natural={media.natural}
            size={size}
            placeholder={media.media.placeholder.cloned()}
            constrain={true}
            animated={media.is_animated()}
            place={media.place(&place)}
        />
    }))
}

/// One preview of a link in a message.
#[component]
pub fn Embed(list: EmbedList, place: MediaPlace) -> Node {
    let embed = list.embeds.get(list.index);
    let known = use_memo((list.clone(), place.channel_id()), with!((list, place) move || {
        let Some(embed) = list.embeds.get(list.index) else { return Default::default() };
        let text = place.channel_id().map(|channel_id| {
            let context = CopyContext { channel_id, mention_channels: None };
            build_message_embed_copy_text(embed, &context, &OmittedUrls::default())
        });
        (text.unwrap_or_default(), Rc::new(get_embed_spoiler_urls(embed, &list.content)))
    }));
    let (copy_text, spoiler_urls): (String, Rc<Vec<Str>>) = known;
    let is_spoiler = !spoiler_urls.is_empty();
    let spoiler = use_spoiler_state(is_spoiler, place.channel_id(), spoiler_urls);
    let Some(embed) = embed.filter(|_| !is_duplicate_embed(&list)) else { return Node::default() };
    let copy = if copy_text.is_empty() {
        Attrs::new()
    } else {
        Attrs::new().set("data-message-copy-block", "true").set("data-message-copy-text", copy_text)
    };
    let content = if has_rich_embed_content(embed) {
        jsx! {
            <div className={styles::container} {..copy} data-search-highlight-scope="message" data-flx="channel.embeds.embed.container">
                <RichEmbed list={list} place={place} />
            </div>
        }
    } else {
        let Some(media) = media_only(embed, &place) else { return Node::default() };
        jsx! {
            <div
                className={styles::container}
                {..copy}
                data-search-highlight-scope="message"
                data-flx="channel.embeds.embed.wrap-media-only-embed.container"
            >
                <div className={styles::mediaFrame} data-flx="channel.embeds.embed.wrap-media-only-embed.media-frame">{media}</div>
            </div>
        }
    };
    wrap_spoiler(is_spoiler, &spoiler, None, content)
}
