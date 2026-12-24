// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalNode.ts, LexicalConstants.ts and the node classes

//! What a node holds, and what a kind of node does differently.

use super::selection::RangeSel;
use super::theme::{self, TextClasses};
use super::wide::Wide;
use std::any::Any;
use std::fmt::Debug;
use std::rc::Rc;
use web_sys::HtmlElement;

/// A node, by its number. All reading and writing goes through the active state.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Key(pub u32);
pub const ROOT: Key = Key(0);

pub mod format {
    pub const BOLD: u32 = 1;
    pub const ITALIC: u32 = 1 << 1;
    pub const STRIKETHROUGH: u32 = 1 << 2;
    pub const UNDERLINE: u32 = 1 << 3;
    pub const CODE: u32 = 1 << 4;
    pub const SUBSCRIPT: u32 = 1 << 5;
    pub const SUPERSCRIPT: u32 = 1 << 6;
    pub const HIGHLIGHT: u32 = 1 << 7;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Normal,
    Token,
    Segmented,
}

#[derive(Clone, Default)]
pub struct ElementBody {
    pub first: Option<Key>,
    pub last: Option<Key>,
    pub size: i32,
    pub text_format: u32,
    pub text_style: Rc<str>,
}

#[derive(Clone, Default)]
pub struct TextBody {
    pub text: Wide,
    pub format: u32,
    pub style: Rc<str>,
    pub mode: Mode,
    pub unmergeable: bool,
}

#[derive(Clone)]
pub enum Body {
    Element(ElementBody),
    Text(TextBody),
    /// A line break or a decorator.
    Leaf,
}

#[derive(Clone)]
pub struct NodeData {
    pub key: Key,
    pub parent: Option<Key>,
    pub prev: Option<Key>,
    pub next: Option<Key>,
    pub class: Rc<dyn Class>,
    pub body: Body,
}

impl NodeData {
    pub fn element(&self) -> Option<&ElementBody> {
        match &self.body {
            Body::Element(body) => Some(body),
            _ => None,
        }
    }
    pub fn text(&self) -> Option<&TextBody> {
        match &self.body {
            Body::Text(body) => Some(body),
            _ => None,
        }
    }
    pub fn class_as<T: Class>(&self) -> Option<&T> {
        (*self.class).as_any().downcast_ref()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Element,
    Text,
    LineBreak,
    Decorator,
}

/// What a kind of node is and does; its own fields live in the type.
pub trait Class: AsAny + Debug {
    /// `getType()`.
    fn kind(&self) -> &'static str;
    fn shape(&self) -> Shape;
    fn is_inline(&self) -> bool {
        self.shape() != Shape::Element
    }
    fn can_be_empty(&self) -> bool {
        true
    }
    fn can_insert_text_before(&self) -> bool {
        true
    }
    fn can_insert_text_after(&self) -> bool {
        true
    }
    fn is_isolated(&self) -> bool {
        false
    }
    /// Says what the node counts as in the text, where that is not what it holds.
    fn text_content(&self) -> Option<Wide> {
        None
    }
    fn create_dom(&self, node: &NodeData) -> HtmlElement;
    /// True asks for a new DOM element.
    fn update_dom(&self, _node: &NodeData, _prev: &NodeData, _dom: &HtmlElement) -> bool {
        false
    }
    /// What is shown inside a decorator's element.
    fn decorate(&self) -> Option<view::Node> {
        None
    }
    fn insert_new_after(&self, _node: Key, _selection: &RangeSel) -> Option<Key> {
        None
    }
    fn collapse_at_start(&self, _node: Key) -> bool {
        false
    }
}

pub trait AsAny: Any {
    fn as_any(&self) -> &dyn Any;
}
impl<T: Any> AsAny for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
pub struct Root;
impl Class for Root {
    fn kind(&self) -> &'static str {
        "root"
    }
    fn shape(&self) -> Shape {
        Shape::Element
    }
    fn create_dom(&self, _node: &NodeData) -> HtmlElement {
        theme::element("div")
    }
    fn collapse_at_start(&self, _node: Key) -> bool {
        true
    }
}

#[derive(Debug)]
pub struct Paragraph;
impl Class for Paragraph {
    fn kind(&self) -> &'static str {
        "paragraph"
    }
    fn shape(&self) -> Shape {
        Shape::Element
    }
    fn create_dom(&self, _node: &NodeData) -> HtmlElement {
        let dom = theme::element("p");
        theme::add_classes(&dom, theme::current().paragraph);
        dom
    }
    fn collapse_at_start(&self, node: Key) -> bool {
        let blank = node.children().iter().all(|child| child.is_text() && child.text_content().trim().is_empty());
        if !blank {
            return false;
        }
        if node.next().is_some() {
            node.select_next(None, None);
        } else if node.prev().is_some() {
            node.select_previous(None, None);
        } else {
            return false;
        }
        node.remove(false);
        true
    }
}

#[derive(Debug)]
pub struct LineBreak;
impl Class for LineBreak {
    fn kind(&self) -> &'static str {
        "linebreak"
    }
    fn shape(&self) -> Shape {
        Shape::LineBreak
    }
    fn text_content(&self) -> Option<Wide> {
        Some(Wide::from("\n"))
    }
    fn create_dom(&self, _node: &NodeData) -> HtmlElement {
        theme::element("br")
    }
}

#[derive(Debug)]
pub struct Text;
impl Class for Text {
    fn kind(&self) -> &'static str {
        "text"
    }
    fn shape(&self) -> Shape {
        Shape::Text
    }
    fn create_dom(&self, node: &NodeData) -> HtmlElement {
        super::text_dom::create(node)
    }
    fn update_dom(&self, node: &NodeData, prev: &NodeData, dom: &HtmlElement) -> bool {
        super::text_dom::update(node, prev, dom)
    }
}

#[derive(Debug)]
pub struct Tab;
impl Class for Tab {
    fn kind(&self) -> &'static str {
        "tab"
    }
    fn shape(&self) -> Shape {
        Shape::Text
    }
    fn can_insert_text_before(&self) -> bool {
        false
    }
    fn can_insert_text_after(&self) -> bool {
        false
    }
    fn create_dom(&self, node: &NodeData) -> HtmlElement {
        super::text_dom::create(node)
    }
    fn update_dom(&self, node: &NodeData, prev: &NodeData, dom: &HtmlElement) -> bool {
        super::text_dom::update(node, prev, dom)
    }
}

pub fn classes_of(format: u32, classes: &TextClasses) -> Vec<&'static str> {
    [
        (format::BOLD, classes.bold),
        (format::CODE, classes.code),
        (format::ITALIC, classes.italic),
        (format::STRIKETHROUGH, classes.strikethrough),
        (format::UNDERLINE, classes.underline),
    ]
    .into_iter()
    .filter(|(flag, class)| format & flag != 0 && !class.is_empty())
    .map(|(_, class)| class)
    .collect()
}
