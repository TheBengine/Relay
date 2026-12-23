// SPDX-License-Identifier: AGPL-3.0-or-later

//! The editor's elements, with the names and the layout that CodeMirror gives them, and where a
//! place in the text is on the screen. All lines are drawn, not only those that are seen.

use super::buffer::{byte_at, utf16, Selected, Selection};
use super::lines::{Line, Part};
use super::phrases::{phrase, Phrase};
use view::prelude::*;
use view::web::{Document, DomRect, Element, Node as DomNode, Range as DomRange};

pub const SWATCH_FROM: &str = "data-swatch-from";

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}
impl Rect {
    fn of(rect: &DomRect) -> Self {
        Self { left: rect.left(), right: rect.right(), top: rect.top(), bottom: rect.bottom() }
    }
    pub fn of_element(element: &Element) -> Self {
        Self::of(&element.get_bounding_client_rect())
    }
    fn at(self, x: f64) -> Self {
        Self { left: x, right: x, ..self }
    }
    pub fn middle(self) -> f64 {
        (self.top + self.bottom) / 2.0
    }
}

struct Piece {
    from: usize,
    to: usize,
    /// A text, or the element that stands for one.
    node: DomNode,
    is_text: bool,
}
struct Drawn {
    line: Line,
    element: HtmlElement,
    /// Counted from the start of the line.
    pieces: Vec<Piece>,
    number: HtmlElement,
    fold: HtmlElement,
    height: f64,
}

pub struct Page {
    pub document: Document,
    pub root: HtmlElement,
    pub announced: HtmlElement,
    pub scroller: HtmlElement,
    pub content: HtmlElement,
    pub gutters: HtmlElement,
    numbers: HtmlElement,
    folds: HtmlElement,
    cursors: HtmlElement,
    selections: HtmlElement,
    drawn: Vec<Drawn>,
}

pub fn element(document: &Document, tag: &str, class: &str) -> HtmlElement {
    // It belongs to the editor's own document, so `dyn_into` would refuse it.
    let element: HtmlElement = document.create_element(tag).expect("the name of an element").unchecked_into();
    if !class.is_empty() {
        element.set_class_name(class);
    }
    element
}
pub fn text_element(document: &Document, tag: &str, class: &str, text: &str) -> HtmlElement {
    let element = element(document, tag, class);
    element.set_text_content(Some(text));
    element
}
pub fn attribute(element: &Element, name: &str, value: &str) {
    let _ = element.set_attribute(name, value);
}
pub fn style(element: &HtmlElement, name: &str, value: &str) {
    if element.style().get_property_value(name).unwrap_or_default() != value {
        let _ = element.style().set_property(name, value);
    }
}
fn pixels(value: f64) -> String {
    format!("{}px", (value * 1e4).round() / 1e4)
}
fn set_class(element: &Element, class: &str, on: bool) {
    let _ = element.class_list().toggle_with_force(class, on);
}
fn append(parent: &DomNode, child: &DomNode) {
    let _ = parent.append_child(child);
}

fn special(document: &Document, c: char) -> HtmlElement {
    let name = match u32::from(c) {
        0 => "null",
        7 => "bell",
        8 => "backspace",
        11 => "vertical tab",
        13 => "carriage return",
        27 => "escape",
        0x200b => "zero width space",
        0x200e => "left-to-right mark",
        0x200f => "right-to-left mark",
        0x2028 => "line separator",
        0x2029 => "paragraph separator",
        0x202d => "left-to-right override",
        0x202e => "right-to-left override",
        0x2066 => "left-to-right isolate",
        0x2067 => "right-to-left isolate",
        0x2069 => "pop directional isolate",
        0xfeff => "zero width no-break space",
        0xfffc => "object replacement",
        _ => "",
    };
    let code = u32::from(c);
    let shown = char::from_u32(9216 + code).filter(|_| code < 32).unwrap_or('•');
    let span = text_element(document, "span", "cm-specialChar", &shown.to_string());
    let name = if name.is_empty() { format!("0x{code:x}") } else { name.to_owned() };
    attribute(&span, "aria-label", &format!("{} {name}", phrase(Phrase::ControlCharacter)));
    attribute(&span, "contenteditable", "false");
    span
}

fn same_parts(one: &[Part], other: &[Part]) -> bool {
    one.len() == other.len() && one.iter().zip(other).all(|pair| match pair {
        (Part::Swatch(one, _), Part::Swatch(other, _)) => one.color == other.color && one.variable == other.variable,
        (one, other) => one == other,
    })
}

impl Page {
    pub fn new(parent: &HtmlElement) -> Self {
        let document = parent.owner_document().unwrap_or_else(dom::document);
        let make = |tag, class| element(&document, tag, class);
        let root = make("div", "cm-editor ͼ1 ͼ3 ͼ4 ͼk");
        let announced = make("div", "cm-announced");
        attribute(&announced, "aria-live", "polite");
        let scroller = make("div", "cm-scroller");
        attribute(&scroller, "tabindex", "-1");
        let gutters = make("div", "cm-gutters cm-gutters-before");
        attribute(&gutters, "aria-hidden", "true");
        style(&gutters, "position", "sticky");
        let numbers = make("div", "cm-gutter cm-lineNumbers");
        let folds = make("div", "cm-gutter cm-foldGutter");
        for (gutter, tag) in [(&numbers, ""), (&folds, "span")] {
            let spacer = make("div", "cm-gutterElement");
            for (name, value) in [("height", "0px"), ("visibility", "hidden"), ("pointer-events", "none")] {
                style(&spacer, name, value);
            }
            match tag {
                "" => spacer.set_text_content(Some("9")),
                tag => append(&spacer, &text_element(&document, tag, "", "›")),
            }
            append(gutter, &spacer);
            append(&gutters, gutter);
        }
        let content = make("div", "cm-content");
        for (name, value) in [
            ("spellcheck", "false"),
            ("autocorrect", "off"),
            ("autocapitalize", "off"),
            ("writingsuggestions", "false"),
            ("translate", "no"),
            ("contenteditable", "true"),
            ("role", "textbox"),
            ("aria-multiline", "true"),
            ("data-language", "css"),
            ("aria-autocomplete", "list"),
        ] {
            attribute(&content, name, value);
        }
        let cursors = make("div", "cm-layer cm-layer-above cm-cursorLayer");
        style(&cursors, "z-index", "150");
        style(&cursors, "animation-duration", "1200ms");
        let selections = make("div", "cm-layer cm-selectionLayer");
        style(&selections, "z-index", "-2");
        for part in [&gutters, &content, &cursors, &selections] {
            append(&scroller, part);
        }
        attribute(&cursors, "aria-hidden", "true");
        attribute(&selections, "aria-hidden", "true");
        append(&root, &announced);
        append(&root, &scroller);
        append(parent, &root);
        Self { document, root, announced, scroller, content, gutters, numbers, folds, cursors, selections, drawn: Vec::new() }
    }

    fn draw_line(&self, line: &Line) -> (HtmlElement, Vec<Piece>) {
        let document = &self.document;
        let row = element(document, "div", "cm-line");
        let mut pieces = Vec::new();
        let mut at = 0;
        let buffer = || {
            let image = element(document, "img", "cm-widgetBuffer");
            attribute(&image, "aria-hidden", "true");
            append(&row, &image);
        };
        // The marks that are open, and the elements they are.
        let mut open: Vec<(&'static str, HtmlElement)> = Vec::new();
        let mut after_text = false;
        for part in &line.parts {
            let length = match part {
                Part::Text { text, class, marks } => {
                    let same = open.iter().zip(marks).take_while(|((open, _), mark)| open == *mark).count();
                    open.truncate(same);
                    for mark in &marks[same..] {
                        let span = element(document, "span", mark);
                        append(open.last().map_or(&row, |(_, outer)| outer), &span);
                        open.push((mark, span));
                    }
                    let holder = open.last().map_or(&row, |(_, outer)| outer);
                    let node: DomNode = document.create_text_node(text).unchecked_into();
                    match class {
                        Some(class) => {
                            let span = element(document, "span", class);
                            append(&span, &node);
                            append(holder, &span);
                        }
                        None => append(holder, &node),
                    }
                    pieces.push(Piece { from: at, to: at + text.len(), node, is_text: true });
                    after_text = true;
                    text.len()
                }
                Part::Swatch(swatch, units) => {
                    open.clear();
                    let button = element(document, "button", css::QuickCssEditorChrome::inlineSwatch);
                    for (name, value) in [("type", "button"), ("tabindex", "-1"), ("aria-hidden", "true"), ("contenteditable", "false")] {
                        attribute(&button, name, value);
                    }
                    attribute(&button, SWATCH_FROM, &units.to_string());
                    style(&button, "--swatch-color", &swatch.color);
                    if !after_text {
                        buffer();
                    }
                    append(&row, &button);
                    buffer();
                    after_text = false;
                    0
                }
                Part::Special(_) | Part::Fold(_) => {
                    open.clear();
                    let span = if let Part::Special(c) = part {
                        special(document, *c)
                    } else {
                        let span = text_element(document, "span", "cm-foldPlaceholder", "…");
                        attribute(&span, "aria-label", &phrase(Phrase::FoldedCode));
                        attribute(&span, "contenteditable", "false");
                        span
                    };
                    if !after_text {
                        buffer();
                    }
                    append(&row, &span);
                    buffer();
                    after_text = false;
                    let length = match part {
                        Part::Fold(text) => text.len(),
                        Part::Special(c) => c.len_utf8(),
                        _ => 0,
                    };
                    pieces.push(Piece { from: at, to: at + length, node: span.unchecked_into(), is_text: false });
                    length
                }
            };
            at += length;
        }
        if pieces.is_empty() {
            append(&row, &element(document, "br", ""));
        }
        (row, pieces)
    }

    /// `foldable` says of each line whether it can be folded up and whether it is.
    pub fn draw(&mut self, lines: Vec<Line>, foldable: &[Option<bool>], placeholder: Option<&str>) {
        let same = |drawn: &Drawn, line: &Line| same_parts(&drawn.line.parts, &line.parts);
        let before = self.drawn.iter().zip(&lines).take_while(|(drawn, line)| same(drawn, line)).count();
        let most = self.drawn.len().min(lines.len()) - before;
        let after = self.drawn.iter().rev().zip(lines.iter().rev()).take(most).take_while(|(drawn, line)| same(drawn, line)).count();
        let (old_end, new_end) = (self.drawn.len() - after, lines.len() - after);
        let next = self.drawn.get(old_end);
        let next = next.map(|next| (next.element.clone(), next.number.clone(), next.fold.clone()));
        let put = |parent: &HtmlElement, child: &HtmlElement, before: Option<&HtmlElement>| {
            let _ = parent.insert_before(child, before.map(|before| before.unchecked_ref()));
        };
        let new: Vec<Drawn> = lines[before..new_end].iter().map(|line| {
            let (row, pieces) = self.draw_line(line);
            let (number, fold) = (element(&self.document, "div", "cm-gutterElement"), element(&self.document, "div", "cm-gutterElement"));
            put(&self.content, &row, next.as_ref().map(|next| &next.0));
            put(&self.numbers, &number, next.as_ref().map(|next| &next.1));
            put(&self.folds, &fold, next.as_ref().map(|next| &next.2));
            Drawn { line: line.clone(), element: row, pieces, number, fold, height: -1.0 }
        }).collect();
        for gone in self.drawn.splice(before..old_end, new) {
            gone.element.remove();
            gone.number.remove();
            gone.fold.remove();
        }
        for (index, line) in lines.into_iter().enumerate() {
            let drawn = &mut self.drawn[index];
            if !(before..new_end).contains(&index) {
                let mut swatches = line.parts.iter().filter_map(|part| if let Part::Swatch(_, units) = part { Some(units) } else { None });
                let old = drawn.line.parts.iter().filter_map(|part| if let Part::Swatch(_, units) = part { Some(units) } else { None });
                if !old.eq(swatches.clone()) {
                    let buttons = drawn.element.query_selector_all(&format!("[{SWATCH_FROM}]"));
                    let buttons = buttons.iter().flat_map(|buttons| (0..buttons.length()).filter_map(|at| buttons.get(at)));
                    for button in buttons {
                        attribute(button.unchecked_ref(), SWATCH_FROM, &swatches.next().map(usize::to_string).unwrap_or_default());
                    }
                }
            }
            drawn.line = line;
            let number = drawn.line.number.to_string();
            if drawn.number.text_content().as_deref() != Some(&*number) {
                drawn.number.set_text_content(Some(&number));
            }
            let sign = match foldable.get(index).copied().flatten() {
                Some(true) => "›",
                Some(false) => "⌄",
                None => "",
            };
            if drawn.fold.text_content().unwrap_or_default() != sign {
                drawn.fold.set_text_content(None);
                if !sign.is_empty() {
                    append(&drawn.fold, &text_element(&self.document, "span", "", sign));
                }
            }
        }
        let digits = "9".repeat(self.drawn.last().map_or(1, |last| last.line.number.to_string().len()));
        if let Some(spacer) = self.numbers.first_element_child().filter(|spacer| spacer.text_content().as_deref() != Some(&*digits)) {
            spacer.set_text_content(Some(&digits));
        }
        self.draw_placeholder(placeholder);
    }
    fn draw_placeholder(&self, text: Option<&str>) {
        let shown = self.content.query_selector(".cm-placeholder").ok().flatten();
        let row = &self.drawn[0].element;
        match (text, shown) {
            (Some(text), None) => {
                let image = element(&self.document, "img", "cm-widgetBuffer");
                attribute(&image, "aria-hidden", "true");
                let span = text_element(&self.document, "span", "cm-placeholder", text);
                attribute(&span, "aria-hidden", "true");
                attribute(&span, "contenteditable", "false");
                style(&span, "pointer-events", "none");
                let _ = row.prepend_with_node_2(&image, &span);
            }
            (Some(text), Some(shown)) => shown.set_text_content(Some(text)),
            (None, Some(shown)) => {
                if let Some(image) = shown.previous_element_sibling() {
                    image.remove();
                }
                shown.remove();
            }
            (None, None) => {}
        }
    }
    pub fn show_active(&self, selection: &Selection, gutter: bool) {
        for drawn in &self.drawn {
            let on = selection.ranges.iter().any(|range| drawn.line.from <= range.head && range.head <= drawn.line.to);
            if drawn.element.class_list().contains("cm-activeLine") != on {
                set_class(&drawn.element, "cm-activeLine", on);
            }
            for sign in [&drawn.number, &drawn.fold] {
                if sign.class_list().contains("cm-activeLineGutter") != (on && gutter) {
                    set_class(sign, "cm-activeLineGutter", on && gutter);
                }
            }
        }
    }
    pub fn show_numbers(&self, shown: bool) {
        match (shown, self.numbers.is_connected()) {
            (true, false) => {
                let _ = self.gutters.prepend_with_node_1(&self.numbers);
            }
            (false, true) => self.numbers.remove(),
            _ => {}
        }
    }
    /// The signs beside the lines get the height of the lines.
    pub fn measure(&mut self) {
        let heights: Vec<f64> = self.drawn.iter().map(|drawn| drawn.element.get_bounding_client_rect().height()).collect();
        let all = self.content.get_bounding_client_rect().height();
        let padding = self.drawn.first().map_or(0.0, |first| {
            first.element.get_bounding_client_rect().top() - self.content.get_bounding_client_rect().top()
        });
        let text: f64 = heights.iter().sum::<f64>() + 2.0 * padding;
        style(&self.gutters, "min-height", &pixels(if all > text + 1.0 { text } else { all }));
        for (index, (drawn, height)) in self.drawn.iter_mut().zip(heights).enumerate() {
            let margin = if index == 0 { pixels(padding) } else { String::new() };
            for sign in [&drawn.number, &drawn.fold] {
                if (drawn.height - height).abs() > 0.001 {
                    style(sign, "height", &pixels(height));
                }
                style(sign, "margin-top", &margin);
            }
            drawn.height = height;
        }
    }

    pub fn line_index(&self, place: usize) -> usize {
        self.drawn.partition_point(|drawn| drawn.line.from <= place).saturating_sub(1)
    }
    pub fn line_at(&self, place: usize) -> &Line {
        &self.drawn[self.line_index(place)].line
    }
    fn range(&self, node: &DomNode, from: usize, to: usize) -> Option<DomRange> {
        let range = self.document.create_range().ok()?;
        range.set_start(node, from as u32).ok()?;
        range.set_end(node, to as u32).ok()?;
        Some(range)
    }
    fn rects(range: &DomRange) -> Vec<Rect> {
        let rects = range.get_client_rects();
        rects.iter().flat_map(|rects| (0..rects.length()).filter_map(|at| rects.get(at))).map(|rect| Rect::of(&rect)).collect()
    }
    /// The edge of the letter behind the place, or of the one before it.
    pub fn coords(&self, place: usize, forward: bool) -> Rect {
        let Some(drawn) = self.drawn.get(self.line_index(place)) else { return Rect::default() };
        let at = place.min(drawn.line.to) - drawn.line.from;
        let behind = drawn.pieces.iter().find(|piece| piece.from <= at && at < piece.to);
        let before = drawn.pieces.iter().find(|piece| piece.from < at && at <= piece.to);
        let (piece, forward) = match (behind, before) {
            (Some(piece), None) => (piece, true),
            (None, Some(piece)) => (piece, false),
            (Some(behind), Some(before)) => (if forward { behind } else { before }, forward),
            (None, None) => {
                let empty = drawn.element.query_selector(".cm-placeholder").ok().flatten();
                let empty = empty.and_then(|shown| shown.first_child()).and_then(|text| self.range(&text, 0, 1));
                if let Some(rect) = empty.and_then(|range| Self::rects(&range).first().copied()) {
                    return rect.at(rect.left);
                }
                let line = drawn.element.query_selector("br").ok().flatten();
                let rect = Rect::of_element(line.as_ref().unwrap_or(&drawn.element));
                return rect.at(rect.left);
            }
        };
        if !piece.is_text {
            let rect = Rect::of_element(piece.node.unchecked_ref());
            return rect.at(if forward { rect.left } else { rect.right });
        }
        let text = piece.node.text_content().unwrap_or_default();
        let inside = at - piece.from;
        let units = utf16(&text[..inside]);
        let rects = if forward {
            let next = text[inside..].chars().next().map_or(0, char::len_utf16);
            self.range(&piece.node, units, units + next)
        } else {
            let last = text[..inside].chars().next_back().map_or(0, char::len_utf16);
            self.range(&piece.node, units - last, units)
        };
        let rects = rects.map(|range| Self::rects(&range)).unwrap_or_default();
        let rect = if forward { rects.last() } else { rects.first() }.copied().unwrap_or_default();
        rect.at(if forward { rect.left } else { rect.right })
    }

    pub fn place_at(&self, x: f64, y: f64) -> usize {
        let index = self.drawn.partition_point(|drawn| Rect::of_element(&drawn.element).bottom <= y).min(self.drawn.len() - 1);
        let drawn = &self.drawn[index];
        let row = Rect::of_element(&drawn.element);
        let view = Rect::of_element(&self.scroller);
        let (x, y) = (x.clamp(row.left + 1.0, (row.right - 1.0).max(row.left + 1.0)), y.clamp(row.top + 1.0, row.bottom - 1.0));
        if view.top < y && y < view.bottom && view.left < x && x < view.right {
            let find = js_sys::Reflect::get(&self.document, &"caretRangeFromPoint".into()).ok();
            let find = find.and_then(|find| find.dyn_into::<js_sys::Function>().ok());
            let range = find.and_then(|find| find.call2(&self.document, &x.into(), &y.into()).ok()).filter(|range| range.is_object());
            let range = range.map(|range| range.unchecked_into::<DomRange>());
            let found = range.and_then(|range| self.place_of(&range.start_container().ok()?, range.start_offset().ok()? as usize));
            if let Some(found) = found.filter(|found| drawn.line.from <= *found && *found <= drawn.line.to) {
                return found;
            }
        }
        // Outside what is seen the browser does not say it.
        let mut best = (f64::MAX, drawn.line.from);
        for piece in &drawn.pieces {
            let places: Vec<usize> = if piece.is_text {
                let text = piece.node.text_content().unwrap_or_default();
                text.char_indices().map(|(at, _)| piece.from + at).chain([piece.to]).collect()
            } else {
                vec![piece.from, piece.to]
            };
            for at in places {
                let place = drawn.line.from + at;
                for rect in [self.coords(place, true), self.coords(place, false)] {
                    let off = (rect.top - y).max(y - rect.bottom).max(0.0);
                    let distance = off * 1000.0 + (rect.left - x).abs();
                    if distance < best.0 {
                        best = (distance, place);
                    }
                }
            }
        }
        best.1
    }
    /// The place in the text of a point in the elements.
    pub fn place_of(&self, node: &DomNode, offset: usize) -> Option<usize> {
        let content: &DomNode = &self.content;
        if node == content {
            return Some(self.drawn.get(offset).map_or(self.drawn.last()?.line.to, |drawn| drawn.line.from));
        }
        let mut row = node.clone();
        while let Some(parent) = row.parent_node().filter(|parent| parent != content) {
            row = parent;
        }
        let drawn = self.drawn.iter().find(|drawn| drawn.element.is_same_node(Some(&row)))?;
        if let Some(piece) = drawn.pieces.iter().find(|piece| piece.is_text && piece.node == *node) {
            let text = node.text_content().unwrap_or_default();
            return Some(drawn.line.from + piece.from + byte_at(&text, offset));
        }
        let child = node.child_nodes().get(offset as u32);
        let mut at = 0;
        for piece in &drawn.pieces {
            let reached = match &child {
                Some(child) => child.contains(Some(&piece.node)) || child.compare_document_position(&piece.node) & DomNode::DOCUMENT_POSITION_FOLLOWING != 0,
                None => !node.contains(Some(&piece.node)) && node.compare_document_position(&piece.node) & DomNode::DOCUMENT_POSITION_FOLLOWING != 0,
            };
            if reached {
                break;
            }
            at = piece.to;
        }
        Some(drawn.line.from + at)
    }
    fn point_of(&self, place: usize) -> Option<(DomNode, u32)> {
        let drawn = self.drawn.get(self.line_index(place))?;
        let at = place.min(drawn.line.to) - drawn.line.from;
        let piece = drawn.pieces.iter().find(|piece| piece.is_text && piece.from <= at && at <= piece.to);
        Some(match piece {
            Some(piece) => {
                let text = piece.node.text_content().unwrap_or_default();
                (piece.node.clone(), utf16(&text[..at - piece.from]) as u32)
            }
            None => (drawn.element.clone().unchecked_into(), 0),
        })
    }
    /// The browser's own selection, for screen readers, writing with an input method and the menu.
    pub fn show_native_selection(&self, selected: Selected) {
        let Some(native) = self.document.default_view().and_then(|window| window.get_selection().ok().flatten()) else { return };
        let (Some(anchor), Some(head)) = (self.point_of(selected.anchor), self.point_of(selected.head)) else { return };
        let is = |node: Option<DomNode>, offset: u32, point: &(DomNode, u32)| node.as_ref() == Some(&point.0) && offset == point.1;
        if !is(native.anchor_node(), native.anchor_offset(), &anchor) || !is(native.focus_node(), native.focus_offset(), &head) {
            let _ = native.set_base_and_extent(&anchor.0, anchor.1, &head.0, head.1);
        }
    }
    /// The text of the line that the browser has changed itself.
    pub fn written_line(&self, place: usize) -> Option<(Line, String)> {
        let drawn = self.drawn.get(self.line_index(place))?;
        Some((drawn.line.clone(), drawn.element.text_content().unwrap_or_default()))
    }
    /// Draws the line anew the next time.
    pub fn forget_line(&mut self, place: usize) {
        let index = self.line_index(place);
        if let Some(drawn) = self.drawn.get_mut(index) {
            drawn.line.parts = vec![Part::Fold(String::new())];
        }
    }

    fn put_marks(&self, layer: &HtmlElement, marks: &[(&str, Rect, bool)]) {
        let view = Rect::of_element(&self.scroller);
        let (left, top) = (view.left - f64::from(self.scroller.scroll_left()), view.top - f64::from(self.scroller.scroll_top()));
        while layer.child_element_count() > marks.len() as u32 {
            if let Some(last) = layer.last_element_child() {
                last.remove();
            }
        }
        for (index, (class, rect, wide)) in marks.iter().enumerate() {
            let mark = match layer.children().item(index as u32) {
                Some(mark) => mark.unchecked_into(),
                None => {
                    let mark = element(&self.document, "div", "");
                    append(layer, &mark);
                    mark
                }
            };
            if mark.class_name() != *class {
                mark.set_class_name(class);
            }
            style(&mark, "left", &pixels(rect.left - left));
            style(&mark, "top", &pixels(rect.top - top));
            style(&mark, "width", &if *wide { pixels((rect.right - rect.left).max(0.0)) } else { String::new() });
            style(&mark, "height", &pixels(rect.bottom - rect.top));
        }
    }
    pub fn draw_selection(&self, selection: &Selection, moved: bool) {
        let mut cursors = Vec::new();
        let mut marks = Vec::new();
        let content = Rect::of_element(&self.content);
        for (index, range) in selection.ranges.iter().enumerate() {
            let class = if index == selection.main { "cm-cursor cm-cursor-primary" } else { "cm-cursor cm-cursor-secondary" };
            cursors.push((class, self.coords(range.head, true), false));
            if range.is_empty() {
                continue;
            }
            let (mut first, mut last) = (self.coords(range.from(), true), self.coords(range.to(), false));
            let (left, right) = (content.left + 6.0, content.right - 2.0);
            let mut add = |rect: Rect| marks.push(("cm-selectionBackground", rect, true));
            if first.top == last.top || first.middle() > last.top {
                add(Rect { right: last.right, ..first });
                continue;
            }
            if last.top - first.bottom > first.bottom - first.top {
                add(Rect { right, ..first });
                add(Rect { left, right, top: first.bottom, bottom: last.top });
            } else {
                let middle = (first.bottom + last.top) / 2.0;
                (first.bottom, last.top) = (middle, middle);
                add(Rect { right, ..first });
            }
            add(Rect { left, ..last });
        }
        self.put_marks(&self.cursors, &cursors);
        self.put_marks(&self.selections, &marks);
        if moved {
            let first = self.cursors.style().get_property_value("animation-name").unwrap_or_default() == "cm-blink";
            style(&self.cursors, "animation-name", if first { "cm-blink2" } else { "cm-blink" });
        }
    }

    pub fn scroll_into_view(&self, place: usize, center: bool) {
        let rect = self.coords(place, true);
        let view = Rect::of_element(&self.scroller);
        let edge = Rect::of_element(&self.gutters).right;
        let (height, bottom) = (f64::from(self.scroller.client_height()), view.top + f64::from(self.scroller.client_height()));
        let up = if center {
            rect.middle() - view.top - height / 2.0
        } else if rect.top < view.top + 5.0 {
            rect.top - view.top - 5.0
        } else if rect.bottom > bottom - 5.0 {
            rect.bottom - bottom + 5.0
        } else {
            0.0
        };
        let right = view.left + f64::from(self.scroller.client_width());
        let aside = if rect.left < edge + 5.0 { rect.left - edge - 5.0 } else { (rect.right - right + 5.0).max(0.0) };
        if up != 0.0 || aside != 0.0 {
            self.scroller.scroll_by_with_x_and_y(aside, up);
        }
    }
}
