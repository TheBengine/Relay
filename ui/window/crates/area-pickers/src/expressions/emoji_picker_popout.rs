// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/components/popouts/EmojiPickerPopout.tsx

use super::expression_picker_popout::ExpressionPickerPopout;
use base::Id;
use state::component_bus::ExpressionTab;
use state::emoji::emoji::EmojiUsageHistory;
use state::emoji::emoji_types::FlatEmoji;
use std::rc::Rc;
use view::prelude::*;

const ONLY_EMOJIS: &[ExpressionTab] = &[ExpressionTab::Emojis];

/// Only the emojis: for reactions and the pictures of roles.
#[component]
pub fn EmojiPickerPopout(
    channel_id: Option<Id>,
    role_icon_guild_id: Option<Id>,
    #[default(EmojiUsageHistory::General)] usage_history: EmojiUsageHistory,
    handle_select: Callback<(Rc<FlatEmoji>, bool)>,
    on_close: Option<Callback>,
) -> Node {
    jsx! {
        <ExpressionPickerPopout channelId={channel_id} roleIconGuildId={role_icon_guild_id} usageHistory={usage_history}
            onEmojiSelect={handle_select} onClose={on_close} visibleTabs={ONLY_EMOJIS} />
    }
}
