// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageSelectionCopyUtils.ts

//! What a selection over messages is as text: each message with its author and time, hidden things left out.

use super::message_selection_copy_text::*;
use base::Id;
use markdown_ast::js::trim;
use view::web::{Element, HtmlImageElement, Node, NodeList, Range, Selection, TreeWalker};
use wasm_bindgen::{JsCast, JsValue};

const MESSAGE_ROW_SELECTOR: &str = "[data-message-id][data-is-group-start]";
const MESSAGE_SELECTION_ROOT_SELECTOR: &str = "[data-message-selection-root=\"true\"]";
const COPY_HIDDEN_SELECTOR: &str = "[data-message-copy-hidden=\"true\"]";
const COPY_TEXT_BLOCK_SELECTOR: &str = "[data-message-copy-block=\"true\"][data-message-copy-text]";
const EMOJI_IMAGE_SELECTOR: &str = "img[data-message-emoji=\"true\"]";
const SHOW_ELEMENT: u32 = 1;
const SHOW_TEXT: u32 = 4;

/// The text of a message as the message knows it.
pub type GetMessagePlaintext<'a> = &'a dyn Fn(Id) -> Option<String>;

struct HeaderInfo {
    elements: Vec<Element>,
    header: Header,
}

struct Copyable {
    blocks: Vec<Element>,
    hidden: Vec<Element>,
}

/// `None`: the browser copies as it always does.
pub fn build_message_selection_copy_text(
    root: &Element,
    selection: Option<&Selection>,
    get_message_plaintext: Option<GetMessagePlaintext>,
) -> Option<String> {
    let selection = selection?;
    let is_inside = |node: Option<Node>| node.is_some_and(|node| root.contains(Some(&node)));
    if !is_inside(selection.anchor_node()) || !is_inside(selection.focus_node()) {
        return None;
    }
    if selection.range_count() == 0 || selection.is_collapsed() {
        return None;
    }
    let range = selection.get_range_at(0).ok().filter(|range| !range.collapsed())?;
    build_message_selection_copy_text_for_range(root, &range, get_message_plaintext)
}

pub fn build_message_selection_copy_text_for_range(
    root: &Element,
    selection_range: &Range,
    get_message_plaintext: Option<GetMessagePlaintext>,
) -> Option<String> {
    let rows = selected_message_rows(root, selection_range);
    if rows.is_empty() {
        return None;
    }
    let mut prepared: Vec<PreparedRowText> = rows
        .iter()
        .filter_map(|row| prepare_row_text(row, selection_range, get_message_plaintext))
        .filter(|row| !row.text.is_empty())
        .collect();
    match prepared.len() {
        0 => Some(String::new()),
        1 => prepared.pop().filter(|row| row.can_override_single_row_copy).map(|row| row.text),
        _ => Some(join_prepared_rows(&prepared)),
    }
}

pub fn get_message_selection_root(node: Option<&Node>) -> Option<Element> {
    closest(&element_for_node(node?)?, MESSAGE_SELECTION_ROOT_SELECTOR)
}

fn closest(element: &Element, selector: &str) -> Option<Element> {
    element.closest(selector).ok().flatten()
}
fn matches(element: &Element, selector: &str) -> bool {
    element.matches(selector).unwrap_or(false)
}
fn first(within: &Element, selector: &str) -> Option<Element> {
    within.query_selector(selector).ok().flatten()
}
fn all(within: &Element, selector: &str) -> Vec<Element> {
    within.query_selector_all(selector).map(|found| elements(&found)).unwrap_or_default()
}
fn elements(found: &NodeList) -> Vec<Element> {
    (0..found.length()).filter_map(|n| found.item(n)?.dyn_into().ok()).collect()
}
fn element_for_node(node: &Node) -> Option<Element> {
    node.dyn_ref::<Element>().cloned().or_else(|| node.parent_element())
}

// ---- which messages ----

fn selected_message_rows(root: &Element, range: &Range) -> Vec<Element> {
    let (start, end) = (boundary_message_row(root, range, true), boundary_message_row(root, range, false));
    let mut selected = Vec::new();
    let (Some(start), Some(end)) = (start, end) else {
        walk_message_rows_from(root, root, |row| {
            if intersects(range, row) {
                selected.push(row.clone());
                return true;
            }
            !is_node_after_range(row, range)
        });
        return selected;
    };
    let (start, end) = if comes_first(&start, &end) { (start, end) } else { (end, start) };
    walk_message_rows_from(root, &start, |row| {
        if intersects(range, row) {
            selected.push(row.clone());
        }
        *row != end
    });
    selected
}

fn boundary_message_row(root: &Element, range: &Range, is_start: bool) -> Option<Element> {
    let (container, offset) = if is_start {
        (range.start_container().ok()?, range.start_offset().ok()?)
    } else {
        (range.end_container().ok()?, range.end_offset().ok()?)
    };
    let around = element_for_node(&container).and_then(|element| closest(&element, MESSAGE_ROW_SELECTOR));
    if let Some(row) = around.filter(|row| root.contains(Some(row))) {
        return Some(row);
    }
    if !container.is_instance_of::<Element>() || !root.contains(Some(&container)) {
        return None;
    }
    let boundary = container.child_nodes().item(if is_start { offset } else { offset.saturating_sub(1) })?;
    let element = boundary.dyn_into::<Element>().ok()?;
    if matches(&element, MESSAGE_ROW_SELECTOR) {
        return Some(element);
    }
    if is_start { first(&element, MESSAGE_ROW_SELECTOR) } else { all(&element, MESSAGE_ROW_SELECTOR).pop() }
}

fn walker(root: &Element, what: u32) -> Option<TreeWalker> {
    root.owner_document()?.create_tree_walker_with_what_to_show(root, what).ok()
}

/// Until `visit` answers false.
fn walk_message_rows_from(root: &Element, start: &Element, mut visit: impl FnMut(&Element) -> bool) {
    let Some(walker) = walker(root, SHOW_ELEMENT) else { return };
    walker.set_current_node(start);
    let mut next = Some(start.clone());
    while let Some(element) = next {
        if matches(&element, MESSAGE_ROW_SELECTOR) && !visit(&element) {
            return;
        }
        next = walker.next_node().ok().flatten().and_then(|node| node.dyn_into().ok());
    }
}

/// `compareNodeOrder(first, second) <= 0`
fn comes_first(first: &Node, second: &Node) -> bool {
    first == second || first.compare_document_position(second) & Node::DOCUMENT_POSITION_PRECEDING == 0
}

// ---- ranges ----

fn contents_of(node: &Node) -> Option<Range> {
    let range = node.owner_document()?.create_range().ok()?;
    range.select_node_contents(node).ok()?;
    Some(range)
}

fn is_node_after_range(node: &Node, range: &Range) -> bool {
    contents_of(node).is_some_and(|own| own.compare_boundary_points(Range::START_TO_END, range).unwrap_or(0) > 0)
}

fn intersects(range: &Range, node: &Node) -> bool {
    range.intersects_node(node).unwrap_or(false)
}

/// Whether `range` begins at `other`'s beginning or before it; whether it ends at its end or after it.
fn covers(range: &Range, other: &Range) -> (bool, bool) {
    let compare = |how| range.compare_boundary_points(how, other).ok();
    (
        compare(Range::START_TO_START).is_some_and(|order| order <= 0),
        compare(Range::END_TO_END).is_some_and(|order| order >= 0),
    )
}

fn is_node_entirely_selected(range: &Range, node: &Node) -> bool {
    contents_of(node).is_some_and(|own| covers(range, &own) == (true, true))
}

/// What `range` and the contents of a node have in common.
fn cut_to(range: &Range, own: &Range) -> Option<Range> {
    let (from_before, to_after) = covers(range, own);
    let cut = range.clone_range();
    if from_before {
        cut.set_start(&own.start_container().ok()?, own.start_offset().ok()?).ok()?;
    }
    if to_after {
        cut.set_end(&own.end_container().ok()?, own.end_offset().ok()?).ok()?;
    }
    (!cut.collapsed()).then_some(cut)
}

fn range_text(range: &Range) -> String {
    let Ok(fragment) = range.clone_contents() else { return String::new() };
    if let Ok(found) = fragment.query_selector_all(EMOJI_IMAGE_SELECTOR) {
        for emoji in elements(&found) {
            let alt = emoji.unchecked_ref::<HtmlImageElement>().alt();
            let _ = emoji.replace_with_with_str_1(&alt);
        }
    }
    fragment.text_content().unwrap_or_default()
}

fn selected_text_for_node(range: &Range, node: &Node) -> String {
    let cut = || cut_to(range, &contents_of(node)?);
    intersects(range, node).then(cut).flatten().map(|cut| range_text(&cut)).unwrap_or_default()
}

// ---- one message ----

fn prepare_row_text(row: &Element, selection: &Range, plaintext: Option<GetMessagePlaintext>) -> Option<PreparedRowText> {
    let own = contents_of(row)?;
    let is_entire_row_selected = covers(selection, &own) == (true, true);
    let range = if is_entire_row_selected { own } else { cut_to(selection, &own)? };
    let copyable = Copyable {
        blocks: selected_copy_blocks(&range),
        hidden: selected_elements(&range, COPY_HIDDEN_SELECTOR),
    };
    let raw = sanitise_copied_text(&copyable_range_text(&range, &copyable));
    if trim(&raw).is_empty() {
        return None;
    }
    let is_group_start = row.get_attribute("data-is-group-start").as_deref() == Some("true");
    let message_plaintext = plaintext
        .filter(|_| is_entire_row_selected)
        .and_then(|plaintext| plaintext(Id::parse(&row.get_attribute("data-message-id")?)?));
    let block = || is_group_start.then(|| block_header_info(row)).flatten();
    let header = block().or_else(|| inline_header_info(row));
    if let Some(info) = header.filter(|info| info.elements.iter().any(|element| intersects(&range, element))) {
        let body = message_plaintext.unwrap_or_else(|| remove_header_prefix(&raw, &info.header));
        return Some(PreparedRowText {
            text: format_header_with_body(&info.header, &body),
            is_group_start,
            can_override_single_row_copy: true,
        });
    }
    Some(PreparedRowText {
        text: message_plaintext.unwrap_or(raw),
        is_group_start,
        can_override_single_row_copy: is_entire_row_selected
            || !copyable.blocks.is_empty()
            || !copyable.hidden.is_empty(),
    })
}

fn copyable_range_text(range: &Range, Copyable { blocks, hidden }: &Copyable) -> String {
    if !blocks.is_empty() && !has_selected_visible_text_outside(range, blocks) {
        let texts: Vec<String> = blocks.iter().map(copy_block_text).filter(|text| !text.is_empty()).collect();
        return texts.join("\n\n");
    }
    let mut text = range_text(range);
    for element in hidden {
        let gone = selected_text_for_node(range, element);
        text = replace_once(text, &gone, "", |text, part| text.rfind(part));
    }
    for element in blocks {
        let copy = copy_block_text(element);
        if !copy.is_empty() {
            let selected = selected_text_for_node(range, element);
            text = replace_once(text, &selected, &copy, |text, part| text.find(part));
        }
    }
    text
}

/// `part`, or `part` without the spaces around it, for `by`.
fn replace_once(text: String, part: &str, by: &str, find: fn(&str, &str) -> Option<usize>) -> String {
    for part in [part, trim(part)] {
        if let Some(at) = Some(part).filter(|part| !part.is_empty()).and_then(|part| find(&text, part)) {
            return format!("{}{by}{}", &text[..at], &text[at + part.len()..]);
        }
    }
    text
}

fn copy_block_text(element: &Element) -> String {
    trim(&element.get_attribute("data-message-copy-text").unwrap_or_default()).to_owned()
}

fn selected_copy_blocks(range: &Range) -> Vec<Element> {
    let mut selected = selected_elements(range, COPY_TEXT_BLOCK_SELECTOR);
    selected.retain(|element| is_copy_block_selected(range, element));
    let outermost = |element: &&Element| {
        let around = |element: &Element| closest(&element.parent_element()?, COPY_TEXT_BLOCK_SELECTOR);
        !std::iter::successors(around(element), around).any(|block| selected.contains(&block))
    };
    selected.iter().filter(outermost).cloned().collect()
}

fn selected_elements(range: &Range, selector: &str) -> Vec<Element> {
    let element = |node: Result<Node, JsValue>| node.ok().as_ref().and_then(element_for_node);
    let start = element(range.start_container());
    let end = element(range.end_container());
    let common = element(range.common_ancestor_container());
    let row = |of: &Option<Element>| closest(of.as_ref()?, MESSAGE_ROW_SELECTOR);
    let scope = row(&start).or_else(|| row(&end)).or_else(|| common.clone());
    let mut found: Vec<Element> = Vec::new();
    let mut add = |element: Element| {
        if !found.contains(&element) {
            found.push(element);
        }
    };
    for mut current in [start, end, common] {
        while let Some(element) = current.filter(|element| scope.as_ref().is_none_or(|scope| scope.contains(Some(element)))) {
            current = element.parent_element();
            if matches(&element, selector) {
                add(element);
            }
        }
    }
    if let Some(scope) = &scope {
        all(scope, selector).into_iter().for_each(add);
    }
    found.retain(|element| intersects(range, element));
    found
}

fn is_copy_block_selected(range: &Range, element: &Element) -> bool {
    let selected = collapse_whitespace(&selected_text_for_node(range, element));
    if selected.is_empty() && !copy_block_text(element).is_empty() {
        return is_node_entirely_selected(range, element);
    }
    if is_node_entirely_selected(range, element) {
        return true;
    }
    let is_table = element.get_attribute("data-message-copy-table").as_deref() == Some("true");
    if is_table && is_table_copy_block_selected(range, element) {
        return true;
    }
    !selected.is_empty() && selected == visible_text(element)
}

fn is_table_copy_block_selected(range: &Range, element: &Element) -> bool {
    let cells = all(element, "th, td");
    !cells.is_empty()
        && cells.iter().all(|cell| {
            if !intersects(range, cell) {
                return false;
            }
            let whole = visible_text(cell);
            whole.is_empty() || collapse_whitespace(&selected_text_for_node(range, cell)) == whole
        })
}

fn has_selected_visible_text_outside(range: &Range, excluded: &[Element]) -> bool {
    let row = |node: Result<Node, JsValue>| closest(&element_for_node(&node.ok()?)?, MESSAGE_ROW_SELECTOR);
    let root = row(range.start_container())
        .or_else(|| row(range.end_container()))
        .or_else(|| row(range.common_ancestor_container()));
    let Some(walker) = root.and_then(|root| walker(&root, SHOW_TEXT)) else { return false };
    while let Ok(Some(text)) = walker.next_node() {
        let Some(parent) = text.parent_element() else { continue };
        if intersects(range, &text)
            && closest(&parent, COPY_HIDDEN_SELECTOR).is_none()
            && !excluded.iter().any(|element| element.contains(Some(&parent)))
            && !trim(&selected_text_for_node(range, &text)).is_empty()
        {
            return true;
        }
    }
    false
}

// ---- author and time ----

fn header_info(elements: Vec<Element>, username: &Element, timestamp: &Element, style: HeaderStyle) -> Option<HeaderInfo> {
    let (username, timestamp) = (visible_text(username), visible_text(timestamp));
    let is_there = !username.is_empty() && !timestamp.is_empty();
    is_there.then_some(HeaderInfo { elements, header: Header { username, timestamp, style } })
}

fn block_header_info(row: &Element) -> Option<HeaderInfo> {
    let parts = |heading: &Element| Some((first(heading, "[data-user-id]")?, first(heading, "time")?));
    let heading = all(row, "h3").into_iter().find(|heading| parts(heading).is_some())?;
    let (username, timestamp) = parts(&heading)?;
    header_info(vec![heading], &username, &timestamp, HeaderStyle::Block)
}

fn inline_header_info(row: &Element) -> Option<HeaderInfo> {
    let prefix = first(row, "[data-compact-message-prefix=\"true\"]")?;
    let username = first(&prefix, "[data-user-id]")?;
    let times = all(row, "time");
    let before = times.iter().find(|time| **time != prefix && comes_first(time, &prefix));
    let timestamp = before.or(times.first())?.clone();
    header_info(vec![timestamp.clone(), prefix], &username, &timestamp, HeaderStyle::Inline)
}

/// On one line, without what is `aria-hidden`.
fn visible_text(element: &Element) -> String {
    collapse_whitespace(&text_content_without_aria_hidden(element))
}

fn text_content_without_aria_hidden(element: &Element) -> String {
    let children = element.child_nodes();
    let mut text = String::new();
    for child in (0..children.length()).filter_map(|n| children.item(n)) {
        if child.node_type() == Node::TEXT_NODE {
            text += &child.text_content().unwrap_or_default();
        }
        let Some(child) = child.dyn_ref::<Element>() else { continue };
        if child.get_attribute("aria-hidden").as_deref() == Some("true") {
            continue;
        }
        text += &if matches(child, EMOJI_IMAGE_SELECTOR) {
            child.unchecked_ref::<HtmlImageElement>().alt()
        } else {
            text_content_without_aria_hidden(child)
        };
    }
    text
}
