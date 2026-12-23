// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/index.tsx and renderers/index.tsx, RendererTypes.ts,
// TextRenderer.tsx

//! Message text on the screen: `<SafeMarkdown content={text} options={MarkdownOptions { .. }} />`.

mod blocks;
mod code;
mod emoji;
mod formatting;
mod jump_link;
mod katex;
mod link;
mod mention;
mod spoiler;
mod timestamp;

use crate::text::{exceeds_emoji_count, parse_markdown_content, should_render_as_jumbo_emojis};
use base::wire::ChannelMention;
use base::Id;
use css::Markup as styles;
use markdown_ast::{js, MarkdownContext, Node as Ast};
use std::borrow::Cow;
use std::rc::Rc;
use view::prelude::*;

pub use emoji::MESSAGE_HOVERED;
pub use link::{is_trusted, LinkDestinationTooltip};
pub use spoiler::{spoilers_auto_reveal, use_spoiler_state, SpoilerState, SpoilerSyncProvider};

const MAX_INTERACTIVE_EMOJI_COUNT: usize = 100;

/// `MarkdownParseOptions`
#[derive(Clone)]
pub struct MarkdownOptions {
    pub context: MarkdownContext,
    pub disable_animated_emoji: bool,
    pub disable_interactions: bool,
    pub disable_emoji_interactions: bool,
    pub disable_emoji_info_card: bool,
    pub channel_id: Option<Id>,
    pub message_id: Option<Id>,
    pub guild_id: Option<Id>,
    pub mention_channels: Rc<Vec<ChannelMention>>,
}

impl Default for MarkdownOptions {
    fn default() -> Self {
        Self::of(MarkdownContext::StandardWithoutJumbo)
    }
}

impl MarkdownOptions {
    pub fn of(context: MarkdownContext) -> Self {
        Self {
            context,
            disable_animated_emoji: false,
            disable_interactions: false,
            disable_emoji_interactions: false,
            disable_emoji_info_card: false,
            channel_id: None,
            message_id: None,
            guild_id: None,
            mention_channels: Rc::default(),
        }
    }
}

impl PartialEq for MarkdownOptions {
    fn eq(&self, other: &Self) -> bool {
        let plain = |o: &Self| {
            let off = [o.disable_animated_emoji, o.disable_interactions, o.disable_emoji_interactions, o.disable_emoji_info_card];
            (o.context, off, o.channel_id, o.message_id, o.guild_id)
        };
        plain(self) == plain(other)
            && (Rc::ptr_eq(&self.mention_channels, &other.mention_channels)
                || (self.mention_channels.is_empty() && other.mention_channels.is_empty()))
    }
}

/// `MarkdownRenderOptions`: the options with what the whole text decides.
#[derive(Clone, PartialEq)]
struct Drawing {
    options: MarkdownOptions,
    jumbo_emojis: bool,
}

impl Drawing {
    fn is_inline(&self) -> bool {
        is_restricted_inline(self.options.context)
    }

    /// Inside links and covered spoilers.
    fn with_still_emojis(&self) -> Rc<Drawing> {
        let mut still = self.clone();
        still.options.disable_emoji_interactions = true;
        Rc::new(still)
    }
}

pub fn is_restricted_inline(context: MarkdownContext) -> bool {
    matches!(context, MarkdownContext::RestrictedInlineReply | MarkdownContext::RestrictedInlinePreview)
}

fn draw_all(nodes: &[Ast], with: &Rc<Drawing>) -> Vec<Node> {
    nodes.iter().map(|node| draw(node, with)).collect()
}

fn draw(node: &Ast, with: &Rc<Drawing>) -> Node {
    match node {
        Ast::Text { content } => {
            let content = if with.is_inline() { Cow::Owned(js::one_line(content)) } else { Cow::Borrowed(content.as_str()) };
            jsx! { <span data-flx="messaging.markdown.renderers.text-renderer.span">{Str::from(content.into_owned())}</span> }
        }
        Ast::Sequence { children } => Node::fragment(draw_all(children, with)),
        Ast::Strong { children, .. } => formatting::strong(draw_all(children, with)),
        Ast::Emphasis { children, .. } => formatting::emphasis(draw_all(children, with)),
        Ast::Underline { children, .. } => formatting::underline(draw_all(children, with)),
        Ast::Strikethrough { children, .. } => formatting::strikethrough(draw_all(children, with)),
        Ast::Spoiler { children, is_block, .. } => {
            let block = *is_block == Some(true) && !with.is_inline();
            jsx! { <spoiler::Spoiler nodes={Rc::new(children.clone())} isBlock={block} drawing={with.clone()} /> }
        }
        Ast::Timestamp { timestamp, style, .. } => {
            jsx! { <timestamp::Timestamp timestamp={*timestamp} style={*style} /> }
        }
        Ast::Blockquote { children, blank_lines, .. } => {
            blocks::blockquote(draw_all(children, with), blank_lines.unwrap_or(1))
        }
        Ast::CodeBlock { language, content, .. } => code::block(language.as_deref(), content, with),
        Ast::InlineCode { content, .. } => {
            jsx! { <code className={styles::inline}>{content}</code> }
        }
        Ast::Link { text, url, .. } => {
            let content = text.as_ref().map(|text| draw(text, &with.with_still_emojis()));
            jsx! { <link::Link url={Str::from(url)} text={content} drawing={with.clone()} /> }
        }
        Ast::Mention { kind, .. } => jsx! { <mention::Mention kind={kind.clone()} drawing={with.clone()} /> },
        Ast::Emoji { kind, .. } => jsx! { <emoji::Emoji kind={kind.clone()} drawing={with.clone()} /> },
        Ast::List { ordered, items } => blocks::list(*ordered, items, with),
        Ast::Heading { level, children } => {
            jsx! { <blocks::Heading level={*level} isInline={with.is_inline()}>{draw_all(children, with)}</blocks::Heading> }
        }
        Ast::Subtext { children } => blocks::subtext(draw_all(children, with), with),
        Ast::Table { header, alignments, rows } => blocks::table(node, header, alignments, rows, with),
        Ast::TableRow { .. } | Ast::TableCell { .. } => Node::Empty,
        Ast::Alert { alert_type, children, .. } => blocks::alert(*alert_type, draw_all(children, with)),
    }
}

/// `render`: the nodes without anything around them.
pub fn render(nodes: &[Ast], options: &MarkdownOptions) -> Node {
    let jumbo_emojis =
        options.context == MarkdownContext::StandardWithJumbo && should_render_as_jumbo_emojis(nodes);
    let mut options = options.clone();
    options.disable_emoji_interactions |= exceeds_emoji_count(nodes, MAX_INTERACTIVE_EMOJI_COUNT);
    let drawing = Rc::new(Drawing { options, jumbo_emojis });
    Node::fragment(draw_all(nodes, &drawing))
}

pub fn wrap_rendered_content(content: Node, context: MarkdownContext) -> Node {
    if !is_restricted_inline(context) {
        return content;
    }
    jsx! {
        <div className={styles::inlineFormat} data-flx="messaging.markdown.renderers.wrap-rendered-content.div">{content}</div>
    }
}

#[component]
pub fn SafeMarkdown(content: Str, options: MarkdownOptions) -> Node {
    let nodes = parse_markdown_content(&content, options.context);
    wrap_rendered_content(render(&nodes, &options), options.context)
}
