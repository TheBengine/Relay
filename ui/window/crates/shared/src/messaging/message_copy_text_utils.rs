// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageCopyTextUtils.ts

//! A whole message as text: what was written, its pictures, stickers and link cards.

use super::attachment_urls;
use super::message_selection_copy_text::trim_line_ends;
use base::constants::channel_constants::message_embed_types;
use base::wire::{Attachment, ChannelMention, Embed, EmbedMedia, Field, MessageSnapshot};
use base::Id;
use markdown::text::plaintext::{
    normalise_url_for_comparison, parse_and_render_to_plaintext, render_ast_to_plaintext, PlaintextOptions,
};
use markdown::text::refs::parse_message_markdown_refs;
use markdown_ast::js::{is_space, trim};
use markdown_ast::{flags_for, MarkdownContext};
use state::user::date_formatting::get_formatted_date_time;
use state::Message;
use std::collections::HashSet;
use std::rc::Rc;

/// Where the text stands, so that mentions get their names.
#[derive(Clone, Debug, Default)]
pub struct CopyContext {
    pub channel_id: Id,
    pub mention_channels: Option<Rc<[ChannelMention]>>,
}

impl CopyContext {
    fn options(&self) -> PlaintextOptions {
        PlaintextOptions {
            channel_id: Some(self.channel_id),
            include_link_urls: true,
            mention_channels: self.mention_channels.clone(),
            ..PlaintextOptions::default()
        }
    }

    fn markdown(&self, content: Option<&str>, context: MarkdownContext) -> String {
        let content = content.filter(|content| !content.is_empty());
        let render = |content| parse_and_render_to_plaintext(content, flags_for(context), &self.options());
        content.map(render).unwrap_or_default()
    }
}

/// Addresses that stand in the message already.
pub type OmittedUrls = HashSet<String>;

/// Parts with an empty line between them, each one once.
#[derive(Default)]
struct Blocks(Vec<String>);

impl Blocks {
    fn add(&mut self, value: &str) {
        let block = normalise_copy_block(value);
        if !block.is_empty() && !self.0.contains(&block) {
            self.0.push(block);
        }
    }
    fn add_field(&mut self, value: Option<&str>) {
        self.add(value.unwrap_or_default());
    }
    fn add_url(&mut self, value: Option<&str>, omitted: &OmittedUrls) {
        let is_omitted = value.and_then(normalise_url_for_comparison).is_some_and(|url| omitted.contains(&url));
        if !is_omitted {
            self.add_field(value);
        }
    }
    fn join(self) -> String {
        trim(&self.0.join("\n\n")).to_owned()
    }
}

fn text<T: AsRef<str>>(field: &Field<T>) -> Option<&str> {
    field.value().map(AsRef::as_ref)
}
fn list<T>(field: &Field<Vec<T>>) -> &[T] {
    field.value().map_or(&[], Vec::as_slice)
}

fn normalise_copy_block(value: &str) -> String {
    let mut text = trim_line_ends(&value.replace("\r\n", "\n").replace('\u{a0}', " "));
    while text.contains("\n\n\n") {
        text = text.replace("\n\n\n", "\n\n");
    }
    trim(&text).to_owned()
}

fn build_omitted_embed_urls(content: &str) -> OmittedUrls {
    let refs = parse_message_markdown_refs(content);
    refs.links.iter().filter_map(|link| normalise_url_for_comparison(&link.url)).collect()
}

pub fn build_message_content_copy_text(nodes: &[markdown_ast::Node], context: &CopyContext) -> String {
    normalise_copy_block(&render_ast_to_plaintext(nodes, &context.options()))
}

// ---- addresses in copied text ----

/// The addresses in a text: `/\bhttps?:\/\/[^\s<>"'`]+/giu` without the punctuation behind them.
fn copy_urls(text: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(next) = text[at..].find(['h', 'H']).map(|next| at + next) {
        at = next + 1;
        let follows_word = text[..next].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        let rest = &text[next..];
        let starts = |with: &str| rest.get(..with.len()).is_some_and(|start| start.eq_ignore_ascii_case(with));
        let scheme = ["https://", "http://"].into_iter().find(|scheme| starts(scheme));
        let Some(scheme) = scheme.filter(|_| !follows_word) else { continue };
        let is_end = |c: char| is_space(c) || matches!(c, '<' | '>' | '"' | '\'' | '`');
        let length = rest[scheme.len()..].find(is_end).map_or(rest.len(), |end| scheme.len() + end);
        if length == scheme.len() {
            continue;
        }
        found.push((next, rest[..length].trim_end_matches([')', ',', '.', ';', ':', '!', '?'])));
        at = next + length;
    }
    found
}

fn replace_urls(text: &str, mut by: impl FnMut(&str) -> base::Str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (at, url) in copy_urls(text) {
        out += &text[done..at];
        out += &by(url);
        done = at + url.len();
    }
    out + &text[done..]
}

pub fn fresh_attachment_urls_in_text(text: &str) -> String {
    replace_urls(text, |url| attachment_urls::fresh(url, true))
}

pub async fn refresh_attachment_urls_in_text(text: &str) -> String {
    let mut refreshed = std::collections::HashMap::new();
    for (_, url) in copy_urls(text) {
        if attachment_urls::may_need_refresh(url) && !refreshed.contains_key(url) {
            refreshed.insert(url.to_owned(), attachment_urls::refresh(url).await);
        }
    }
    if refreshed.is_empty() {
        return text.to_owned();
    }
    replace_urls(text, |url| refreshed.get(url).cloned().unwrap_or_else(|| url.to_owned().into()))
}

// ---- the parts of a message ----

fn build_attachment_copy_text(attachment: &Attachment) -> String {
    let mut blocks = Blocks::default();
    blocks.add(text(&attachment.title).filter(|title| !title.is_empty()).unwrap_or(&attachment.filename));
    blocks.add_field(text(&attachment.description));
    blocks.add_field(text(&attachment.url));
    blocks.join()
}

fn media_of(embed: &Embed) -> [Option<&EmbedMedia>; 4] {
    [&embed.image, &embed.thumbnail, &embed.video, &embed.audio].map(Field::value)
}

fn is_media_only_embed(embed: &Embed) -> bool {
    let is_empty = |field| text(field).is_none_or(str::is_empty);
    is_empty(&embed.title)
        && is_empty(&embed.description)
        && embed.author.value().is_none()
        && embed.footer.value().is_none()
        && list(&embed.fields).is_empty()
        && (embed.provider.value().is_none() || *embed.r#type == *message_embed_types::GIFV)
        && media_of(embed).iter().any(Option::is_some)
}

fn should_omit_embed(embed: &Embed, omitted: &OmittedUrls) -> bool {
    text(&embed.url).and_then(normalise_url_for_comparison).is_some_and(|url| omitted.contains(&url))
}

/// `embedAllowsMarkdown` of channel/components/embeds/EmbedRenderUtils.ts
pub fn embed_allows_markdown(embed: &Embed) -> bool {
    [message_embed_types::RICH, message_embed_types::BLUESKY].contains(&&*embed.r#type)
}

/// `omitted`: addresses that are said already.
pub fn build_message_embed_copy_text(embed: &Embed, context: &CopyContext, omitted: &OmittedUrls) -> String {
    let mut blocks = Blocks::default();
    let media = media_of(embed);
    let url = text(&embed.url);
    if is_media_only_embed(embed) {
        blocks.add_url(url, omitted);
        if url.is_none_or(str::is_empty) {
            media.iter().for_each(|media| blocks.add_url(media.map(|media| &*media.url), omitted));
        }
        return blocks.join();
    }
    let inline = |text| context.markdown(text, MarkdownContext::RestrictedInlineReply);
    let long = |text| context.markdown(text, MarkdownContext::RestrictedEmbedDescription);
    blocks.add_field(embed.provider.value().map(|provider| &*provider.name));
    blocks.add(&inline(embed.author.value().map(|author| &*author.name)));
    if embed_allows_markdown(embed) {
        blocks.add(&inline(text(&embed.title)));
        blocks.add(&long(text(&embed.description)));
    } else {
        blocks.add_field(text(&embed.title));
        blocks.add_field(text(&embed.description));
    }
    if *embed.r#type != *message_embed_types::BLUESKY {
        for field in list(&embed.fields) {
            let parts = [inline(Some(&field.name)), long(Some(&field.value))];
            let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
            blocks.add(trim(&parts.join("\n\n")));
        }
    }
    blocks.add(&inline(embed.footer.value().map(|footer| &*footer.text)));
    if let Some(at) = embed.timestamp.value() {
        blocks.add(&get_formatted_date_time(at.ms()));
    }
    media.iter().for_each(|media| blocks.add_field(media.and_then(|media| text(&media.description))));
    blocks.add_url(url, omitted);
    media.iter().for_each(|media| blocks.add_url(media.map(|media| &*media.url), omitted));
    for child in list(&embed.children) {
        blocks.add(&build_message_embed_copy_text(child, context, omitted));
    }
    blocks.join()
}

fn add_embeds(blocks: &mut Blocks, content: &str, embeds: &[Embed], context: &CopyContext) {
    let omitted = build_omitted_embed_urls(content);
    for embed in embeds.iter().filter(|embed| !should_omit_embed(embed, &omitted)) {
        blocks.add(&build_message_embed_copy_text(embed, context, &omitted));
    }
}

pub fn build_message_snapshot_copy_text(snapshot: &MessageSnapshot, context: &CopyContext, include_embeds: bool) -> String {
    let own = snapshot.mention_channels.value().map(|channels| channels.as_slice().into());
    let context = CopyContext { mention_channels: own.or_else(|| context.mention_channels.clone()), ..*context };
    let mut blocks = Blocks::default();
    blocks.add(&context.markdown(Some(&snapshot.content), MarkdownContext::StandardWithoutJumbo));
    for attachment in list(&snapshot.attachments) {
        blocks.add(&build_attachment_copy_text(attachment));
    }
    if include_embeds {
        add_embeds(&mut blocks, &snapshot.content, list(&snapshot.embeds), &context);
    }
    list(&snapshot.stickers).iter().for_each(|sticker| blocks.add(&sticker.name));
    blocks.join()
}

/// `options.channelId` is always the message's own channel.
pub fn build_user_message_copy_text(message: &Message, include_embeds: bool) -> String {
    let context =
        CopyContext { channel_id: message.channel_id, mention_channels: Some(message.mention_channels.clone()) };
    let mut blocks = Blocks::default();
    blocks.add(&context.markdown(Some(&message.content), MarkdownContext::StandardWithoutJumbo));
    for snapshot in message.message_snapshots.iter().flat_map(|snapshots| snapshots.iter()) {
        blocks.add(&build_message_snapshot_copy_text(snapshot, &context, include_embeds));
    }
    message.sticker_items.iter().for_each(|sticker| blocks.add(&sticker.name));
    for attachment in message.attachments.iter() {
        blocks.add(&build_attachment_copy_text(attachment));
    }
    if include_embeds {
        add_embeds(&mut blocks, &message.content, &message.embeds, &context);
    }
    blocks.join()
}
