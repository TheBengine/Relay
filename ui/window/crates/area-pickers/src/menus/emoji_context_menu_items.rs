// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/EmojiContextMenuItems.tsx

use super::expression_context_menu_items::{ExpressionContextMenuItems, ExpressionInlineMenuItems};
use super::expression_menu_config::ExpressionItem;
use state::emoji::emoji_types::FlatEmoji;
use std::rc::Rc;
use view::prelude::*;

/// The menu of its own.
#[component]
pub fn EmojiContextMenuItems(emoji: Rc<FlatEmoji>, on_close: Callback) -> Node {
    jsx! { <ExpressionContextMenuItems item={ExpressionItem::Emoji(emoji)} onClose={on_close} /> }
}

/// Part of the menu of a message.
#[component]
pub fn EmojiInlineMenuItems(emoji: Rc<FlatEmoji>, on_close: Callback) -> Node {
    jsx! { <ExpressionInlineMenuItems item={ExpressionItem::Emoji(emoji)} onClose={on_close} /> }
}
