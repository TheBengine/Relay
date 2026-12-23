// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/search/SearchTokenNode.ts and
// fluxer_app/src/features/search/utils/SearchQueryParser.ts (SearchChipRole, SearchChip, resolveSearchChipDeletion)

use crate::core::node::{Class, Key, NodeData, Shape};
use crate::core::wide::Wide;
use crate::core::{text_dom, theme};
use css::LexicalSearchInput as styles;
use std::rc::Rc;
use web_sys::HtmlElement;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchChipRole {
    Key,
    Value,
    /// A value the filter does not understand.
    UnappliedValue,
}
impl SearchChipRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Key => "key",
            Self::Value => "value",
            Self::UnappliedValue => "unapplied-value",
        }
    }
    fn class(self) -> &'static str {
        match self {
            Self::Key => styles::tokenKey,
            Self::Value => styles::tokenValue,
            Self::UnappliedValue => styles::tokenUnapplied,
        }
    }
}

/// A part of the query that is drawn as a chip. Offsets count UTF-16 units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchChip {
    pub role: SearchChipRole,
    pub exclude: bool,
    pub start: i32,
    pub end: i32,
    /// Its text can be changed letter by letter; the others go away whole.
    pub mutable: bool,
}

/// Finds the chips of a query, in order: `tokenize(query).chips` of the search.
pub type SearchTokenizer = Rc<dyn Fn(&Wide) -> Vec<SearchChip>>;

/// The chip a delete at the caret takes away as a whole.
pub fn resolve_search_chip_deletion(chips: &[SearchChip], caret: i32, is_forward: bool) -> Option<SearchChip> {
    let is_within = |chip: &&SearchChip| match is_forward {
        true => caret >= chip.start && caret < chip.end,
        false => caret > chip.start && caret <= chip.end,
    };
    chips.iter().filter(|chip| !chip.mutable).find(is_within).copied()
}

#[derive(Debug, PartialEq)]
pub struct SearchTokenNode {
    pub role: SearchChipRole,
    pub exclude: bool,
}
impl Class for SearchTokenNode {
    fn kind(&self) -> &'static str {
        "search-token"
    }
    fn shape(&self) -> Shape {
        Shape::Text
    }
    fn create_dom(&self, node: &NodeData) -> HtmlElement {
        let dom = text_dom::create(node);
        theme::add_classes(&dom, styles::tokenBase);
        theme::add_classes(&dom, self.role.class());
        let _ = dom.set_attribute("data-search-token", self.role.as_str());
        if self.exclude {
            theme::add_classes(&dom, styles::tokenExclude);
            let _ = dom.set_attribute("data-search-token-exclude", "true");
        }
        dom
    }
    fn update_dom(&self, node: &NodeData, prev: &NodeData, dom: &HtmlElement) -> bool {
        prev.class_as::<Self>() != Some(self) || text_dom::update(node, prev, dom)
    }
}

pub fn create_search_token_node(text: Wide, role: SearchChipRole, exclude: bool) -> Key {
    Key::create_text(SearchTokenNode { role, exclude }, text)
}
