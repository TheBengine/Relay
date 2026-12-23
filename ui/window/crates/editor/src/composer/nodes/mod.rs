// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of nodes a message is made of.

/// What a kind of text does like any other text, with one more class on its element.
macro_rules! drawn_as_text {
    ($class:expr) => {
        fn shape(&self) -> crate::core::node::Shape {
            crate::core::node::Shape::Text
        }
        fn create_dom(&self, node: &crate::core::node::NodeData) -> web_sys::HtmlElement {
            let dom = crate::core::text_dom::create(node);
            crate::core::theme::add_classes(&dom, $class);
            dom
        }
        fn update_dom(
            &self,
            node: &crate::core::node::NodeData,
            prev: &crate::core::node::NodeData,
            dom: &web_sys::HtmlElement,
        ) -> bool {
            crate::core::text_dom::update(node, prev, dom)
        }
    };
}
/// No text goes into it from its edges.
macro_rules! closed_at_edges {
    () => {
        fn can_insert_text_before(&self) -> bool {
            false
        }
        fn can_insert_text_after(&self) -> bool {
            false
        }
    };
}

pub mod composer_atomic_token_node;
pub mod composer_blockquote_line_node;
pub mod composer_blockquote_marker_node;
pub mod composer_command_node;
pub mod composer_custom_emoji_node;
pub mod composer_mention_node;
pub mod composer_plain_segment_node;
pub mod composer_standard_emoji_node;
pub mod pills;
pub mod slash_optional_hint_node;
pub mod slash_separator_node;
pub mod slash_slot_node;
pub mod slash_slot_placeholder_node;
pub mod syntax_marker_node;

use crate::core::node::Key;
use crate::core::theme;
use web_sys::HtmlElement;

/// The element around what a decorator shows.
fn host(class: &str, name: &str, value: &str) -> HtmlElement {
    let span = theme::element("span");
    if !class.is_empty() {
        span.set_class_name(class);
    }
    let _ = span.set_attribute(name, value);
    span.set_spellcheck(false);
    span
}

/// Plain text that is read as markdown: neither a segment nor a command.
pub fn is_plain_text_leaf(node: Key) -> bool {
    use composer_command_node::ComposerCommandNode;
    use composer_plain_segment_node::ComposerPlainSegmentNode;
    node.is_text() && !node.is::<ComposerPlainSegmentNode>() && !node.is::<ComposerCommandNode>()
}
