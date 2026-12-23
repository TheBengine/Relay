// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageCopyTextUtils.ts. Attachment addresses of Relay do not run out,
// so nothing is asked for anew before copying.

use super::plaintext::{normalise_url_for_comparison, parse_and_render_to_plaintext, render_ast_to_plaintext, PlaintextOptions};
use super::refs::parse_message_markdown_refs;
use base::constants::channel_constants::message_embed_types::{BLUESKY, GIFV, RICH};
use base::wire::{Attachment, ChannelMention, Embed, Field, MessageSnapshot};
use base::{Id, Str};
use markdown_ast::{flags_for, MarkdownContext, Node};
use state::user::date_formatting::get_formatted_date_time;
use state::Message;
use std::collections::HashSet;
use std::rc::Rc;

#[derive(Clone)]
pub struct CopyContext {
    pub channel_id: Id,
    pub mention_channels: Option<Rc<[ChannelMention]>>,
    pub include_embeds: bool,
}

impl CopyContext {
    pub fn of(channel_id: Id) -> Self {
        Self { channel_id, mention_channels: None, include_embeds: true }
    }
    fn options(&self) -> PlaintextOptions {
        PlaintextOptions {
            channel_id: Some(self.channel_id),
            include_link_urls: true,
            mention_channels: self.mention_channels.clone(),
            ..PlaintextOptions::default()
        }
    }
    fn render(&self, content: &str, context: MarkdownContext) -> String {
        if content.is_empty() {
            return String::new();
        }
        parse_and_render_to_plaintext(content, flags_for(context), &self.options())
    }
}

/// What JavaScript's `trim` takes off.
fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() && c != '\u{85}' || c == '\u{feff}')
}

fn normalise(value: &str) -> String {
    let value = value.replace("\r\n", "\n").replace('\u{a0}', " ");
    let mut lines: Vec<&str> = value.split('\n').collect();
    let last = lines.len() - 1;
    for line in &mut lines[..last] {
        *line = line.trim_end_matches([' ', '\t']);
    }
    let mut value = lines.join("\n");
    while value.contains("\n\n\n") {
        value = value.replace("\n\n\n", "\n\n");
    }
    trim(&value).to_owned()
}

/// Paragraphs, each once.
#[derive(Default)]
struct Blocks(Vec<String>);

impl Blocks {
    fn add(&mut self, value: &str) {
        let block = normalise(value);
        if !block.is_empty() && !self.0.contains(&block) {
            self.0.push(block);
        }
    }
    fn add_field(&mut self, value: &Field<Str>) {
        if let Some(value) = value.value() {
            self.add(value);
        }
    }
    fn add_url(&mut self, value: Option<&Str>, omitted: &HashSet<String>) {
        let Some(value) = value else { return };
        if !normalise_url_for_comparison(value).is_some_and(|url| omitted.contains(&url)) {
            self.add(value);
        }
    }
    fn join(self) -> String {
        trim(&self.0.join("\n\n")).to_owned()
    }
}

fn omitted_embed_urls(content: &str) -> HashSet<String> {
    let links = parse_message_markdown_refs(content).links;
    links.iter().filter_map(|link| normalise_url_for_comparison(&link.url)).collect()
}

pub fn build_message_content_copy_text(nodes: &[Node], context: &CopyContext) -> String {
    normalise(&render_ast_to_plaintext(nodes, &context.options()))
}

fn attachment_text(attachment: &Attachment) -> String {
    let mut blocks = Blocks::default();
    blocks.add(attachment.title.value().filter(|title| !title.is_empty()).unwrap_or(&attachment.filename));
    blocks.add_field(&attachment.description);
    blocks.add_field(&attachment.url);
    blocks.join()
}

fn has_text(value: &Field<Str>) -> bool {
    value.value().is_some_and(|value| !value.is_empty())
}

fn media_urls(embed: &Embed) -> impl Iterator<Item = Option<&Str>> {
    [&embed.image, &embed.thumbnail, &embed.video, &embed.audio].map(|media| media.value().map(|media| &media.url)).into_iter()
}

fn is_media_only(embed: &Embed) -> bool {
    let has_words = has_text(&embed.title)
        || has_text(&embed.description)
        || embed.author.value().is_some()
        || embed.footer.value().is_some()
        || embed.fields.value().is_some_and(|fields| !fields.is_empty())
        || (embed.provider.value().is_some() && embed.r#type != GIFV);
    !has_words && media_urls(embed).any(|url| url.is_some())
}

fn embed_text(embed: &Embed, context: &CopyContext, omitted: &HashSet<String>) -> String {
    let mut blocks = Blocks::default();
    if is_media_only(embed) {
        blocks.add_url(embed.url.value(), omitted);
        if blocks.0.is_empty() && !has_text(&embed.url) {
            media_urls(embed).for_each(|url| blocks.add_url(url, omitted));
        }
        return blocks.join();
    }
    let inline = |text: &str| context.render(text, MarkdownContext::RestrictedInlineReply);
    let full = |text: &str| context.render(text, MarkdownContext::RestrictedEmbedDescription);
    if let Some(provider) = embed.provider.value() {
        blocks.add(&provider.name);
    }
    if let Some(author) = embed.author.value() {
        blocks.add(&inline(&author.name));
    }
    if embed_allows_markdown(embed) {
        blocks.add(&embed.title.value().map(|title| inline(title)).unwrap_or_default());
        blocks.add(&embed.description.value().map(|text| full(text)).unwrap_or_default());
    } else {
        blocks.add_field(&embed.title);
        blocks.add_field(&embed.description);
    }
    if embed.r#type != BLUESKY {
        for field in embed.fields.value().into_iter().flatten() {
            let mut both = Blocks::default();
            // The source joins the two without comparing them.
            both.0 = [inline(&field.name), full(&field.value)].into_iter().filter(|text| !text.is_empty()).collect();
            blocks.add(&both.join());
        }
    }
    if let Some(footer) = embed.footer.value() {
        blocks.add(&inline(&footer.text));
    }
    if let Some(at) = embed.timestamp.value() {
        blocks.add(&get_formatted_date_time(at.ms()));
    }
    for media in [&embed.image, &embed.thumbnail, &embed.video, &embed.audio] {
        if let Some(media) = media.value() {
            blocks.add_field(&media.description);
        }
    }
    blocks.add_url(embed.url.value(), omitted);
    media_urls(embed).for_each(|url| blocks.add_url(url, omitted));
    for child in embed.children.value().into_iter().flatten() {
        blocks.add(&embed_text(child, context, omitted));
    }
    blocks.join()
}

/// `embedAllowsMarkdown` of channel/components/embeds/EmbedRenderUtils.ts
pub fn embed_allows_markdown(embed: &Embed) -> bool {
    embed.r#type == RICH || embed.r#type == BLUESKY
}

pub fn build_message_embed_copy_text(embed: &Embed, context: &CopyContext) -> String {
    embed_text(embed, context, &HashSet::new())
}

fn add_embeds(blocks: &mut Blocks, embeds: &[Embed], content: &str, context: &CopyContext) {
    if !context.include_embeds || embeds.is_empty() {
        return;
    }
    let omitted = omitted_embed_urls(content);
    for embed in embeds {
        let url = embed.url.value().and_then(|url| normalise_url_for_comparison(url));
        if !url.is_some_and(|url| omitted.contains(&url)) {
            blocks.add(&embed_text(embed, context, &omitted));
        }
    }
}

pub fn build_message_snapshot_copy_text(snapshot: &MessageSnapshot, context: &CopyContext) -> String {
    let mentions = snapshot.mention_channels.value().map(|channels| channels.clone().into());
    let context = CopyContext { mention_channels: mentions.or(context.mention_channels.clone()), ..context.clone() };
    let content = snapshot.content.clone();
    let mut blocks = Blocks::default();
    blocks.add(&context.render(&content, MarkdownContext::StandardWithoutJumbo));
    for attachment in snapshot.attachments.value().into_iter().flatten() {
        blocks.add(&attachment_text(attachment));
    }
    add_embeds(&mut blocks, snapshot.embeds.value().map(Vec::as_slice).unwrap_or_default(), &content, &context);
    for sticker in snapshot.stickers.value().into_iter().flatten() {
        blocks.add(&sticker.name);
    }
    blocks.join()
}

pub fn build_user_message_copy_text(message: &Message, include_embeds: bool) -> String {
    let context = CopyContext {
        channel_id: message.channel_id,
        mention_channels: Some(message.mention_channels.clone()),
        include_embeds,
    };
    let mut blocks = Blocks::default();
    blocks.add(&context.render(&message.content, MarkdownContext::StandardWithoutJumbo));
    for snapshot in message.message_snapshots.iter().flat_map(|snapshots| snapshots.iter()) {
        blocks.add(&build_message_snapshot_copy_text(snapshot, &context));
    }
    for sticker in message.sticker_items.iter() {
        blocks.add(&sticker.name);
    }
    for attachment in message.attachments.iter() {
        blocks.add(&attachment_text(attachment));
    }
    add_embeds(&mut blocks, &message.embeds, &message.content, &context);
    blocks.join()
}
