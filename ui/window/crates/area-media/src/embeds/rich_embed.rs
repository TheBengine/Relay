// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/channel_embed/RichEmbed.tsx

use super::channel_embed_shared::{
    border_color, build_gallery_attachments, collect_gallery_images, responsive_width, EmbedList, ValidMedia,
    EMBED_MEDIA_MAX_WIDTH, EMBED_TEXT_OUTER_WIDTH,
};
use super::embed_media_renderer::{embed_media, inline_thumbnail};
use super::embed_parts::{
    embed_description, embed_fields, embed_provider, embed_title, EmbedAuthorComponent, EmbedFooterComponent,
};
use crate::attachments::attachment_mosaic::AttachmentMosaic;
use crate::place::MediaPlace;
use base::constants::channel_constants::message_embed_types::{ARTICLE, IMAGE};
use base::wire::Embed;
use css::{ChannelEmbed as styles, Markup};
use shared::messaging::message_copy_text_utils::embed_allows_markdown;
use view::prelude::*;

fn is_youtube(embed: &Embed) -> bool {
    let url = embed.provider.value().and_then(|provider| provider.url.value());
    url.and_then(|url| web_sys::Url::new(url).ok()).is_some_and(|url| url.hostname() == "www.youtube.com")
}

#[component]
pub fn RichEmbed(list: EmbedList, place: MediaPlace) -> Node {
    let Some(embed) = list.embeds.get(list.index) else { return Node::default() };
    let has_video = ValidMedia::of(&embed.video).is_some();
    let has_image = ValidMedia::of(&embed.image).is_some();
    let thumbnail = ValidMedia::of(&embed.thumbnail);
    let has_media = has_video || has_image || thumbnail.is_some();
    let gallery = collect_gallery_images(&list);
    let shows_gallery = gallery.len() > 1 || (!has_media && !gallery.is_empty());
    let shows_media = has_media || shows_gallery;
    let is_picture = embed.r#type == ARTICLE || embed.r#type == IMAGE;
    let beside = thumbnail.filter(|_| !has_video && !has_image && !is_picture && !shows_gallery);
    let max_width = if shows_media && beside.is_none() { EMBED_MEDIA_MAX_WIDTH } else { EMBED_TEXT_OUTER_WIDTH };
    let allows_markdown = embed_allows_markdown(embed);
    let context = (place.message_id(), place.channel_id());
    let (footer, timestamp) = (embed.footer.cloned(), embed.timestamp.value().map(|at| at.ms()));
    jsx! {
        <article
            className={cx![styles::embed, styles::embedFull, Markup::markup]}
            data-search-highlight-scope="message"
            style={style! {
                "border-inline-start" => format!("4px solid {}", border_color(embed.color.cloned())),
                "max-width" => responsive_width(max_width),
            }}
            data-flx="channel.embeds.embed.rich-embed.embed"
        >
            <div className={styles::gridContainer} data-flx="channel.embeds.embed.rich-embed.grid-container">
                <div
                    className={cx![styles::grid, (beside.is_some(), styles::hasThumbnail)]}
                    data-flx="channel.embeds.embed.rich-embed.grid"
                >
                    <div className={styles::embedContent} data-flx="channel.embeds.embed.rich-embed.embed-content">
                        {embed.provider.value().map(|provider| embed_provider(provider, context))}
                        {embed.author.cloned().map(|author| jsx! { <EmbedAuthorComponent author={author} context={context} /> })}
                        {embed.title.cloned().map(|title| embed_title(title, &embed.url, allows_markdown, context))}
                        {embed.description.cloned().filter(|_| !is_youtube(embed)).map(|text| {
                            embed_description(text, allows_markdown, context)
                        })}
                        {embed.fields.value().map(|fields| embed_fields(fields, context))}
                        {(shows_media && beside.is_none()).then(|| jsx! {
                            <div className={styles::embedMedia} data-flx="channel.embeds.embed.rich-embed.embed-media">
                                {if shows_gallery {
                                    let place = MediaPlace { embed_index: None, on_delete: None, ..place.clone() };
                                    let attachments = build_gallery_attachments(gallery, embed);
                                    jsx! { <AttachmentMosaic attachments={attachments} place={place} /> }
                                } else {
                                    embed_media(embed, &place)
                                }}
                            </div>
                        })}
                        {(footer.is_some() || timestamp.is_some()).then(|| jsx! {
                            <EmbedFooterComponent footer={footer} timestamp={timestamp} context={context} />
                        })}
                    </div>
                    {beside.map(|thumbnail| jsx! {
                        <div className={styles::embedThumbnail} data-flx="channel.embeds.embed.rich-embed.embed-thumbnail">
                            {inline_thumbnail(&thumbnail, &place)}
                        </div>
                    })}
                </div>
            </div>
        </article>
    }
}
