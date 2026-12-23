// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/markdown/Plaintext.ts

use super::dates::format_timestamp;
use crate::lookup::lookup;
use base::constants::channel_constants::channel_types;
use base::constants::guild_constants::ROLES_PAGE_MENTION_PLAIN_TEXT;
use base::text::utf16_len;
use base::wire::ChannelMention;
use base::{tr, Id, Str};
use markdown_ast::{is_bare_link, js, web, AlertType, EmojiKind, MentionKind, Node, TableAlignment};
use std::rc::Rc;

const HIDDEN_SPOILER_PLACEHOLDER: &str = "█████";

#[derive(Clone, Debug)]
pub struct PlaintextOptions {
    pub channel_id: Option<Id>,
    pub preserve_markdown: bool,
    pub hide_spoilers: bool,
    pub hidden_spoiler_text: Option<Str>,
    pub include_emoji_names: bool,
    pub include_link_urls: bool,
    pub mention_channels: Option<Rc<[ChannelMention]>>,
    /// Whether names may come from what this window knows.
    pub resolve_from_stores: bool,
}

impl Default for PlaintextOptions {
    fn default() -> Self {
        Self {
            channel_id: None,
            preserve_markdown: false,
            hide_spoilers: false,
            hidden_spoiler_text: None,
            include_emoji_names: true,
            include_link_urls: false,
            mention_channels: None,
            resolve_from_stores: true,
        }
    }
}

fn is_copyable_channel(kind: u32) -> bool {
    use channel_types::*;
    matches!(
        kind,
        GUILD_TEXT
            | GUILD_ANNOUNCEMENT
            | GUILD_VOICE
            | GUILD_STAGE_VOICE
            | GUILD_LINK
            | GUILD_CATEGORY
            | ANNOUNCEMENT_THREAD
            | PUBLIC_THREAD
            | PRIVATE_THREAD
            | GUILD_FORUM
            | GUILD_MEDIA
    )
}

fn is_block(node: &Node) -> bool {
    matches!(
        node,
        Node::Alert { .. }
            | Node::Blockquote { .. }
            | Node::CodeBlock { .. }
            | Node::Heading { .. }
            | Node::List { .. }
            | Node::Subtext { .. }
            | Node::Table { .. }
            | Node::TableRow { .. }
            | Node::Spoiler { is_block: Some(true), .. }
    )
}

fn indent_continuation_lines(text: &str, width: usize) -> String {
    text.replace('\n', &format!("\n{}", " ".repeat(width)))
}

fn quoted(text: &str) -> String {
    format!("> {}", text.replace('\n', "\n> "))
}

impl PlaintextOptions {
    fn marked(&self, mark: &str, children: &[Node]) -> String {
        let content = self.nodes(children);
        if self.preserve_markdown {
            format!("{mark}{content}{mark}")
        } else {
            content
        }
    }

    fn node(&self, node: &Node) -> String {
        match node {
            Node::Text { content } => content.clone(),
            Node::Strong { children, .. } => self.marked("**", children),
            Node::Emphasis { children, .. } => self.marked("*", children),
            Node::Underline { children, .. } => self.marked("__", children),
            Node::Strikethrough { children, .. } => self.marked("~~", children),
            Node::Spoiler { .. } if self.hide_spoilers => {
                self.hidden_spoiler_text.as_deref().unwrap_or(HIDDEN_SPOILER_PLACEHOLDER).to_owned()
            }
            Node::Spoiler { children, is_block: Some(true), .. } if self.preserve_markdown => {
                format!("||\n{}\n||", self.nodes(children))
            }
            Node::Spoiler { children, .. } => self.marked("||", children),
            Node::Heading { level, children } => {
                let content = self.nodes(children);
                if self.preserve_markdown {
                    format!("{} {content}", "#".repeat((*level).into()))
                } else {
                    content
                }
            }
            Node::Subtext { children } | Node::Sequence { children } => self.nodes(children),
            Node::List { ordered, items } => {
                let start = items.first().and_then(|item| item.ordinal).unwrap_or(1);
                let line = |(index, item): (usize, &markdown_ast::ListItem)| {
                    let content = self.nodes(&item.children);
                    let prefix = match (ordered, self.preserve_markdown) {
                        (true, _) => format!("{}. ", start.saturating_add(index)),
                        (false, true) => "- ".into(),
                        (false, false) => "• ".into(),
                    };
                    format!("{prefix}{}", indent_continuation_lines(js::trim(&content), utf16_len(&prefix)))
                };
                items.iter().enumerate().map(line).collect::<Vec<_>>().join("\n")
            }
            Node::CodeBlock { content, .. } if !self.preserve_markdown => content.clone(),
            Node::CodeBlock { language, content, .. } => {
                let end = if content.ends_with('\n') { "" } else { "\n" };
                format!("```{}\n{content}{end}```", language.as_deref().unwrap_or_default())
            }
            Node::InlineCode { content, .. } if self.preserve_markdown => format!("`{content}`"),
            Node::InlineCode { content, .. } => content.clone(),
            Node::Link { text: Some(text), url, .. } => {
                let text = self.node(text);
                if is_bare_link(&text, url) {
                    text
                } else if self.preserve_markdown {
                    format!("[{text}]({url})")
                } else if self.include_link_urls
                    && normalise_url_for_comparison(&text) != normalise_url_for_comparison(url)
                {
                    format!("{text} ({url})")
                } else {
                    text
                }
            }
            Node::Link { url, .. } => url.clone(),
            Node::Mention { kind, .. } => self.mention(kind),
            Node::Timestamp { timestamp, style, .. } => format_timestamp(*timestamp, *style),
            Node::Emoji { kind: EmojiKind::Standard { raw, .. }, .. } => raw.clone(),
            Node::Emoji { kind: EmojiKind::Custom { name, .. }, .. } if self.include_emoji_names => format!(":{name}:"),
            Node::Emoji { .. } => String::new(),
            Node::Blockquote { children, blank_lines, .. } if self.preserve_markdown => {
                if children.is_empty() {
                    quoted(&"\n".repeat(blank_lines.unwrap_or(1).clamp(1, 100) - 1))
                } else {
                    quoted(&self.nodes(children))
                }
            }
            Node::Blockquote { children, .. } => self.nodes(children),
            Node::Table { header, alignments, rows } => self.table(header, alignments, rows),
            Node::Alert { alert_type, children, .. } => {
                let content = self.nodes(children);
                let label = alert_label(*alert_type);
                if self.preserve_markdown {
                    format!("> [!{}]\n{}", format!("{alert_type:?}").to_uppercase(), quoted(&content))
                } else if content.is_empty() {
                    label.to_string()
                } else {
                    format!("{label}\n{content}")
                }
            }
            Node::TableRow { cells } => self.cells(cells).join(" | "),
            Node::TableCell { .. } => self.cell(node),
        }
    }

    fn cell(&self, cell: &Node) -> String {
        let text = self.nodes(cell.children().unwrap_or_default());
        js::trim(&join_lines(&text)).to_owned()
    }

    fn cells(&self, cells: &[Node]) -> Vec<String> {
        cells.iter().map(|cell| self.cell(cell)).collect()
    }

    /// `renderTableNodeToMarkdown`
    fn table(&self, header: &Node, alignments: &[TableAlignment], rows: &[Node]) -> String {
        let cells = |row: &Node| self.cells(row.children().unwrap_or_default());
        let (header, body) = (cells(header), rows.iter().map(cells).collect::<Vec<_>>());
        let widest = body.iter().map(Vec::len).max().unwrap_or(0);
        let columns = header.len().max(widest).max(alignments.len()).max(1);
        let line = |mut cells: Vec<String>| {
            cells.resize(columns.max(cells.len()), String::new());
            let cells: Vec<_> = cells.iter().map(|cell| cell.replace('|', "\\|")).collect();
            format!("| {} |", cells.join(" | "))
        };
        let marks = (0..columns).map(|column| match alignments.get(column) {
            Some(TableAlignment::Left) => ":---".to_owned(),
            Some(TableAlignment::Center) => ":---:".to_owned(),
            Some(TableAlignment::Right) => "---:".to_owned(),
            _ => "---".to_owned(),
        });
        let mut lines = vec![line(header), line(marks.collect())];
        lines.extend(body.into_iter().map(line));
        lines.join("\n")
    }

    fn mention(&self, kind: &MentionKind) -> String {
        let lookup = lookup();
        let guild = || lookup.channel(self.channel_id?)?.guild_id;
        match kind {
            MentionKind::User { .. } if !self.resolve_from_stores => format!("@{}", tr!("unknown-mention")),
            MentionKind::User { id } => {
                let name = Id::parse(id).and_then(|user| lookup.user_name(user, guild(), self.channel_id));
                format!("@{}", name.as_deref().unwrap_or(id))
            }
            MentionKind::Role { id } => {
                let role = || lookup.role(guild()?, Id::parse(id)?);
                match self.resolve_from_stores.then(role).flatten() {
                    Some(role) => format!("@{}", role.name),
                    None => format!("@{}", tr!("unknown-role")),
                }
            }
            MentionKind::Channel { id } => {
                let id = Id::parse(id);
                let known = id.filter(|_| self.resolve_from_stores).and_then(|id| lookup.channel(id));
                let told = || self.mention_channels.iter().flat_map(|all| all.iter()).find(|told| Some(told.id) == id);
                let name = known.filter(|channel| is_copyable_channel(channel.kind)).map(|channel| channel.name);
                let name = name.or_else(|| {
                    told().filter(|told| is_copyable_channel(told.r#type)).map(|told| told.name.clone())
                });
                match name {
                    Some(name) => format!("#{name}"),
                    None => format!("#{}", tr!("unknown-channel")),
                }
            }
            MentionKind::Everyone => "@everyone".into(),
            MentionKind::Here => "@here".into(),
            MentionKind::Command { .. } => command_name(kind),
            MentionKind::GuildNavigation { .. } => ROLES_PAGE_MENTION_PLAIN_TEXT.into(),
        }
    }

    fn nodes(&self, nodes: &[Node]) -> String {
        let mut result = String::new();
        let mut after_block = false;
        for node in nodes {
            let text = self.node(node);
            let block = is_block(node);
            let new_line = !text.is_empty()
                && !result.is_empty()
                && !result.ends_with('\n')
                && (after_block || (block && !text.starts_with('\n')));
            if new_line {
                let last_line = result.rsplit('\n').next().unwrap_or_default();
                if !(self.preserve_markdown && last_line == "> ") {
                    result.truncate(result.trim_end_matches([' ', '\t']).len());
                }
                result.push('\n');
            }
            result.push_str(&text);
            after_block = block;
        }
        result
    }
}

/// `/name group subcommand`
pub(crate) fn command_name(kind: &MentionKind) -> String {
    let MentionKind::Command { name, subcommand_group, subcommand, .. } = kind else { return String::new() };
    let more = [subcommand_group, subcommand].into_iter().flatten().filter(|part| !part.is_empty());
    more.fold(format!("/{name}"), |whole, part| whole + " " + part)
}

fn alert_label(kind: AlertType) -> Str {
    match kind {
        AlertType::Tip => tr!("Tip"),
        AlertType::Important => tr!("Important"),
        AlertType::Warning => tr!("Warning"),
        AlertType::Caution => tr!("Caution"),
        AlertType::Note => tr!("Note"),
    }
}

/// `text.replace(/\s*\n+\s*/g, ' ')`
fn join_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(js::is_space) {
        out.push_str(&rest[..start]);
        let space = &rest[start..];
        let end = space.find(|c| !js::is_space(c)).unwrap_or(space.len());
        out.push_str(if space[..end].contains('\n') { " " } else { &space[..end] });
        rest = &space[end..];
    }
    out + rest
}

pub fn normalise_url_for_comparison(value: &str) -> Option<String> {
    let href = web::parse(value)?.href;
    Some(href.strip_suffix('/').map(str::to_owned).unwrap_or(href))
}

/// A table as markdown, for `data-message-copy-text`.
pub fn render_table_node_to_markdown(table: &Node, options: &PlaintextOptions) -> String {
    match table {
        Node::Table { header, alignments, rows } => options.table(header, alignments, rows),
        _ => String::new(),
    }
}

fn trim_spaces_before_line_breaks(text: &str, preserve_markdown: bool) -> String {
    let mut lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len() - 1;
    for line in &mut lines[..last] {
        if !(preserve_markdown && *line == "> ") {
            *line = line.trim_end_matches([' ', '\t']);
        }
    }
    lines.join("\n")
}

/// The text of a message as it is copied, shown in notifications and read aloud.
pub fn render_ast_to_plaintext(nodes: &[Node], options: &PlaintextOptions) -> String {
    let mut text = trim_spaces_before_line_breaks(&options.nodes(nodes), options.preserve_markdown);
    while text.contains("\n\n\n") {
        text = text.replace("\n\n\n", "\n\n");
    }
    text.trim_matches('\n').to_owned()
}

pub fn parse_and_render_to_plaintext(content: &str, parser_flags: u32, options: &PlaintextOptions) -> String {
    render_ast_to_plaintext(&markdown_ast::parse(content, parser_flags), options)
}
