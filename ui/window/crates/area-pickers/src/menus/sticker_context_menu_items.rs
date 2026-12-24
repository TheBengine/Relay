// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/StickerContextMenuItems.tsx

use super::expression_context_menu_items::{ExpressionContextMenuItems, ExpressionInlineMenuItems};
use super::expression_menu_config::ExpressionItem;
use state::expressions::guild_sticker::GuildSticker;
use std::rc::Rc;
use view::prelude::*;

/// The menu of its own.
#[component]
pub fn StickerContextMenuItems(sticker: Rc<GuildSticker>, on_close: Callback) -> Node {
    jsx! { <ExpressionContextMenuItems item={ExpressionItem::Sticker(sticker)} onClose={on_close} /> }
}

/// Part of the menu of a message.
#[component]
pub fn StickerInlineMenuItems(sticker: Rc<GuildSticker>, on_close: Callback) -> Node {
    jsx! { <ExpressionInlineMenuItems item={ExpressionItem::Sticker(sticker)} onClose={on_close} /> }
}
