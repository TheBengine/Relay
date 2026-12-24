// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/channel_embed/EmbedParts.tsx

use super::embed_link::{EmbedLink, LinkContext};
use base::wire::{EmbedAuthor, EmbedField, EmbedFooter, EmbedProvider as Provider, Field};
use css::ChannelEmbed as styles;
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::messaging::media_proxy_utils::{build_media_proxy_url, MediaProxyOptions};
use state::user::date_formatting::get_relative_date_string;
use view::prelude::*;

const MAX_INLINE_PER_ROW: usize = 3;

/// An address, but only if there is something in it.
fn filled(url: &Field<Str>) -> Option<Str> {
    url.cloned().filter(|url| !url.is_empty())
}

fn icon_src(proxy_url: &Field<Str>, allow_motion: bool) -> Option<Str> {
    let still = MediaProxyOptions { format: Some("webp"), ..MediaProxyOptions::default() };
    let options = if allow_motion { MediaProxyOptions::default() } else { still };
    filled(proxy_url).map(|url| build_media_proxy_url(&url, options))
}

fn inline_text(text: Str, linked: bool, context: LinkContext) -> Node {
    let options = MarkdownOptions {
        message_id: context.0,
        channel_id: context.1,
        disable_emoji_interactions: linked,
        ..MarkdownOptions::of(MarkdownContext::RestrictedInlineReply)
    };
    jsx! { <SafeMarkdown content={text} options={options} /> }
}

fn full_text(text: Str, context: LinkContext) -> Node {
    let options = MarkdownOptions {
        message_id: context.0,
        channel_id: context.1,
        ..MarkdownOptions::of(MarkdownContext::RestrictedEmbedDescription)
    };
    jsx! { <SafeMarkdown content={text} options={options} /> }
}

pub fn embed_provider(provider: &Provider, context: LinkContext) -> Node {
    let name = provider.name.clone();
    jsx! {
        <div className={styles::embedProvider} data-flx="channel.embeds.embed.embed-provider.embed-provider">
            {match filled(&provider.url) {
                Some(url) => jsx! { <EmbedLink url={url} context={context}>{name}</EmbedLink> },
                None => jsx! { <span data-flx="channel.embeds.embed.embed-provider.span">{name}</span> },
            }}
        </div>
    }
}

#[component]
pub fn EmbedAuthorComponent(author: EmbedAuthor, context: LinkContext) -> Node {
    let allow_motion = use_should_animate(ShouldAnimateKind::Gif, true, false, false);
    let name = author.name.clone();
    jsx! {
        <div className={styles::embedAuthor} data-flx="channel.embeds.embed.embed-author-component.embed-author">
            {icon_src(&author.proxy_icon_url, allow_motion).map(|src| jsx! {
                <img
                    alt=""
                    className={styles::embedAuthorIcon}
                    src={src}
                    width={24}
                    height={24}
                    data-flx="channel.embeds.embed.embed-author-component.embed-author-icon"
                />
            })}
            {match filled(&author.url) {
                Some(url) => jsx! {
                    <EmbedLink
                        className={Some(cx![styles::embedAuthorName, styles::embedAuthorNameLink])}
                        url={url}
                        context={context}
                    >
                        {inline_text(name, true, context)}
                    </EmbedLink>
                },
                None => jsx! {
                    <span className={styles::embedAuthorName} data-flx="channel.embeds.embed.embed-author-component.embed-author-name--2">
                        {inline_text(name, false, context)}
                    </span>
                },
            }}
        </div>
    }
}

pub fn embed_title(title: Str, url: &Field<Str>, markdown: bool, context: LinkContext) -> Node {
    if title.is_empty() {
        return Node::default();
    }
    let url = filled(url);
    let content = if markdown { inline_text(title, url.is_some(), context) } else { title.into_node() };
    jsx! {
        <div className={styles::embedTitle} data-flx="channel.embeds.embed.embed-title.embed-title">
            {match url {
                Some(url) => jsx! { <EmbedLink url={url} context={context}>{content}</EmbedLink> },
                None => jsx! { <span data-flx="channel.embeds.embed.embed-title.span">{content}</span> },
            }}
        </div>
    }
}

pub fn embed_description(description: Str, markdown: bool, context: LinkContext) -> Node {
    if description.is_empty() {
        return Node::default();
    }
    jsx! {
        <div className={styles::embedDescription} data-flx="channel.embeds.embed.embed-description.embed-description">
            {if markdown { full_text(description, context) } else { description.into_node() }}
        </div>
    }
}

/// Short fields stand up to three beside each other.
fn group_fields(fields: &[EmbedField]) -> Vec<Vec<&EmbedField>> {
    let mut groups: Vec<Vec<&EmbedField>> = Vec::new();
    let mut is_open = false;
    for field in fields {
        match groups.last_mut().filter(|group| field.inline && is_open && group.len() < MAX_INLINE_PER_ROW) {
            Some(group) => group.push(field),
            None => groups.push(vec![field]),
        }
        is_open = field.inline;
    }
    groups
}

pub fn embed_fields(fields: &[EmbedField], context: LinkContext) -> Node {
    if fields.is_empty() {
        return Node::default();
    }
    let groups = group_fields(fields);
    let cells = groups.iter().enumerate().flat_map(|(group_index, group)| {
        let span = 12 / group.len();
        group.iter().enumerate().map(move |(index, field)| {
            let start = index * span + 1;
            jsx! {
                <div
                    className={styles::embedField}
                    key={format!("{group_index}-{index}")}
                    style={style! { "grid-column" => format!("{start} / {}", start + span) }}
                    data-flx="channel.embeds.embed.embed-fields.embed-field"
                >
                    <div className={styles::embedFieldName} data-flx="channel.embeds.embed.embed-fields.embed-field-name">
                        {inline_text(field.name.clone(), false, context)}
                    </div>
                    <div className={styles::embedFieldValue} data-flx="channel.embeds.embed.embed-fields.embed-field-value">
                        {full_text(field.value.clone(), context)}
                    </div>
                </div>
            }
        })
    });
    jsx! {
        <div className={styles::embedFields} data-flx="channel.embeds.embed.embed-fields.embed-fields">
            {cells.collect::<Vec<Node>>()}
        </div>
    }
}

#[component]
pub fn EmbedFooterComponent(footer: Option<EmbedFooter>, timestamp: Option<f64>, context: LinkContext) -> Node {
    let allow_motion = use_should_animate(ShouldAnimateKind::Gif, true, false, false);
    let time = timestamp.map(get_relative_date_string).filter(|time| !time.is_empty());
    if footer.is_none() && time.is_none() {
        return Node::default();
    }
    let icon = footer.as_ref().and_then(|footer| icon_src(&footer.proxy_icon_url, allow_motion));
    let text = footer.map(|footer| footer.text).filter(|text| !text.is_empty());
    let has_text = text.is_some();
    jsx! {
        <div
            className={cx![styles::embedFooter, (icon.is_some(), styles::hasThumbnail)]}
            data-flx="channel.embeds.embed.embed-footer-component.embed-footer"
        >
            {icon.map(|src| jsx! {
                <img
                    alt=""
                    className={styles::embedFooterIcon}
                    src={src}
                    width={20}
                    height={20}
                    data-flx="channel.embeds.embed.embed-footer-component.embed-footer-icon"
                />
            })}
            <div className={styles::embedFooterText} data-flx="channel.embeds.embed.embed-footer-component.embed-footer-text">
                {text.map(|text| inline_text(text, false, context))}
                {time.map(|time| jsx! {
                    <>
                        {has_text.then(|| jsx! {
                            <>
                                {"\u{200b}"}
                                <div
                                    className={styles::embedFooterSeparator}
                                    data-flx="channel.embeds.embed.embed-footer-component.embed-footer-separator"
                                />
                                {"\u{200b}"}
                            </>
                        })}
                        <span data-flx="channel.embeds.embed.embed-footer-component.span">{time}</span>
                    </>
                })}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_fields_stand_in_rows_of_three() {
        let row = |marks: &str| {
            let fields: Vec<EmbedField> =
                marks.chars().map(|mark| EmbedField { inline: mark == 'i', ..EmbedField::default() }).collect();
            group_fields(&fields).iter().map(Vec::len).collect::<Vec<_>>()
        };
        assert_eq!(row("iiiii"), [3, 2]);
        assert_eq!(row("ibii"), [1, 1, 2]);
        assert_eq!(row("bb"), [1, 1]);
        assert_eq!(row(""), [0; 0]);
    }
}
