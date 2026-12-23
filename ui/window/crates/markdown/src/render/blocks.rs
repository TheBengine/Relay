// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/common/BlockElements.tsx and
// MarkdownBlockAttributes.ts

use super::{draw_all, Drawing};
use crate::text::{render_table_node_to_markdown, PlaintextOptions};
use base::tr;
use css::Markup as styles;
use icons::{Icon, InfoIcon, LightbulbFilamentIcon, WarningCircleIcon, WarningIcon, WarningOctagonIcon};
use markdown_ast::{AlertType, ListItem, Node as Ast, TableAlignment};
use std::rc::Rc;
use view::prelude::*;

pub(super) fn blockquote(children: Vec<Node>, blank_lines: usize) -> Node {
    let height = blank_lines.clamp(1, 100) as f64 * 1.5;
    jsx! {
        <div
            className={styles::blockquoteContainer}
            data-flx="messaging.markdown.renderers.common.block-elements.blockquote-renderer.div"
            data-markdown-block="blockquote"
        >
            <div
                className={styles::blockquoteDivider}
                data-flx="messaging.markdown.renderers.common.block-elements.blockquote-renderer.div--2"
                data-markdown-block="blockquote-divider"
            />
            <blockquote
                className={styles::blockquoteContent}
                data-flx="messaging.markdown.renderers.common.block-elements.blockquote-renderer.blockquote"
                data-markdown-block="blockquote-content"
            >
                {if children.is_empty() {
                    jsx! {
                        <span
                            className={styles::blockquoteEmptyContent}
                            style={style! { "--blockquote-empty-content-min-height" => format!("{height}em") }}
                            aria-hidden="true"
                            data-flx="messaging.markdown.renderers.common.block-elements.blockquote-renderer.empty-content"
                        />
                    }
                } else {
                    Node::fragment(children)
                }}
            </blockquote>
        </div>
    }
}

pub(super) fn list(ordered: bool, items: &[ListItem], with: &Rc<Drawing>) -> Node {
    let inline = with.is_inline();
    let class = cx![(inline, styles::inlineFormat)];
    let block = (!inline).then_some("list");
    let item_flx = if ordered {
        "messaging.markdown.renderers.common.block-elements.list-renderer.li--2"
    } else {
        "messaging.markdown.renderers.common.block-elements.list-renderer.li"
    };
    let children: Vec<Node> = items
        .iter()
        .map(|item| jsx! { <li className={class.clone()} data-flx={item_flx}>{draw_all(&item.children, with)}</li> })
        .collect();
    if !ordered {
        return jsx! {
            <ul
                className={class}
                data-flx="messaging.markdown.renderers.common.block-elements.list-renderer.tag"
                data-markdown-block={block}
            >
                {children}
            </ul>
        };
    }
    let start = items.first().and_then(|item| item.ordinal).unwrap_or(1);
    let largest = start.max((start + items.len()).saturating_sub(1));
    jsx! {
        <ol
            data-flx="messaging.markdown.renderers.common.block-elements.list-renderer.tag--2"
            data-markdown-block={block}
            className={inline.then_some(styles::inlineFormat)}
            start={start}
            style={style! { "--totalCharacters" => largest.to_string().len() }}
        >
            {children}
        </ol>
    }
}

/// What a heading is called in an address: "Set up the server!" is `set-up-the-server`.
fn heading_id(text: &str) -> String {
    let mut id = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            id.push(c);
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    id.truncate(id.trim_end_matches('-').len());
    id
}

#[component]
pub(super) fn Heading(level: u8, is_inline: bool, children: Node) -> Node {
    let node = use_ref(|| None::<HtmlElement>);
    use_effect((is_inline, level), move || {
        let Some(node) = node.get().filter(|_| !is_inline && level <= 3) else { return };
        let id = heading_id(&node.text_content().unwrap_or_default());
        if !id.is_empty() {
            node.set_id(&id);
        }
    });
    let tag = match level {
        1 => "h1",
        2 => "h2",
        3 => "h3",
        4 => "h4",
        5 => "h5",
        _ => "h6",
    };
    let attrs = Attrs::new()
        .refer(node)
        .set("class", cx![(is_inline, styles::inlineFormat)])
        .set("data-flx", "messaging.markdown.renderers.common.block-elements.heading-renderer.tag")
        .set("data-markdown-block", (!is_inline).then_some("heading"));
    Node::element(tag, None, attrs, vec![children])
}

pub(super) fn subtext(children: Vec<Node>, with: &Rc<Drawing>) -> Node {
    if with.is_inline() {
        return Node::fragment(children);
    }
    jsx! {
        <small
            data-flx="messaging.markdown.renderers.common.block-elements.subtext-renderer.small"
            data-markdown-block="subtext"
        >
            {children}
        </small>
    }
}

fn table_row(row: &Ast, is_header: bool, alignments: &[TableAlignment], with: &Rc<Drawing>) -> Node {
    let Ast::TableRow { cells } = row else { return Node::Empty };
    let cells = cells.iter().enumerate().map(|(at, cell)| {
        let Ast::TableCell { children } = cell else { return Node::Empty };
        let alignment = match alignments.get(at) {
            Some(TableAlignment::Left) => Some(styles::alignLeft),
            Some(TableAlignment::Center) => Some(styles::alignCenter),
            Some(TableAlignment::Right) => Some(styles::alignRight),
            _ => None,
        };
        let (tag, class) = if is_header { ("th", styles::tableHeader) } else { ("td", styles::tableCell) };
        let attrs = Attrs::new()
            .set("scope", is_header.then_some("col"))
            .set("class", cx![class, alignment])
            .set("data-flx", "messaging.markdown.renderers.common.block-elements.render-table-cell.cell-tag");
        Node::element(tag, None, attrs, draw_all(children, with))
    });
    jsx! {
        <tr data-flx="messaging.markdown.renderers.common.block-elements.render-table-row.tr">{cells.collect::<Vec<_>>()}</tr>
    }
}

pub(super) fn table(node: &Ast, header: &Ast, alignments: &[TableAlignment], rows: &[Ast], with: &Rc<Drawing>) -> Node {
    let options = PlaintextOptions {
        channel_id: with.options.channel_id,
        preserve_markdown: false,
        include_emoji_names: true,
        ..PlaintextOptions::default()
    };
    jsx! {
        <div
            className={styles::tableContainer}
            data-message-copy-block="true"
            data-message-copy-table="true"
            data-message-copy-text={render_table_node_to_markdown(node, &options)}
            data-flx="messaging.markdown.renderers.common.block-elements.table-renderer.div"
            data-markdown-block="table-container"
        >
            <table
                className={styles::table}
                data-flx="messaging.markdown.renderers.common.block-elements.table-renderer.table"
                data-markdown-table="true"
            >
                <thead data-flx="messaging.markdown.renderers.common.block-elements.table-renderer.thead">
                    {table_row(header, true, alignments, with)}
                </thead>
                <tbody data-flx="messaging.markdown.renderers.common.block-elements.table-renderer.tbody">
                    {rows.iter().map(|row| table_row(row, false, alignments, with)).collect::<Vec<_>>()}
                </tbody>
            </table>
        </div>
    }
}

pub(super) fn alert(kind: AlertType, children: Vec<Node>) -> Node {
    let (icon, class, title) = match kind {
        AlertType::Note => (InfoIcon::ICON, styles::alertNote, tr!("Note")),
        AlertType::Tip => (LightbulbFilamentIcon::ICON, styles::alertTip, tr!("Tip")),
        AlertType::Important => (WarningIcon::ICON, styles::alertImportant, tr!("Important")),
        AlertType::Warning => (WarningOctagonIcon::ICON, styles::alertWarning, tr!("Warning")),
        AlertType::Caution => (WarningCircleIcon::ICON, styles::alertCaution, tr!("Caution")),
    };
    jsx! {
        <div
            className={cx![styles::alert, class]}
            data-flx="messaging.markdown.renderers.common.block-elements.alert-renderer.div"
            data-markdown-block="alert"
        >
            <div
                className={styles::alertTitle}
                data-flx="messaging.markdown.renderers.common.block-elements.alert-renderer.div--2"
            >
                <Icon
                    icon={icon}
                    className={styles::alertIcon}
                    data-flx="messaging.markdown.renderers.common.block-elements.alert-renderer.icon"
                />
                {title}
            </div>
            <div
                className={styles::alertContent}
                data-flx="messaging.markdown.renderers.common.block-elements.alert-renderer.div--3"
            >
                {children}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn heading_ids() {
        assert_eq!(super::heading_id("  Set up — the Server! "), "set-up-the-server");
        assert_eq!(super::heading_id("æøå"), "");
    }
}
