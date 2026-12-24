// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/UnreadBadgesSubmenu.ts

use base::constants::notification_constants::message_notifications;
use base::tr;
use ui::action_menu::MenuEntry;
use view::prelude::*;

/// `on_select` is told `None` for the default.
pub fn unread_badges_submenu(current_level: i64, default_label: Str, on_select: impl Fn(Option<i64>) + 'static) -> MenuEntry {
    let on_select = Callback::new(on_select);
    let option = |level: i64, label: Str| {
        let on_select = on_select.clone();
        let chosen = (level != message_notifications::INHERIT).then_some(level);
        MenuEntry::radio(label, current_level == level, move || on_select.call(chosen))
    };
    let options = vec![
        option(message_notifications::INHERIT, default_label),
        option(message_notifications::ALL_MESSAGES, tr!("All messages")),
        option(message_notifications::ONLY_MENTIONS, tr!("Only mentions")),
        option(message_notifications::NO_MESSAGES, tr!("Nothing")),
    ];
    MenuEntry::submenu(tr!("Unread badges"), options)
}
