// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MemberListGroupHeader.tsx

use shared::role_icon::RoleIcon;
use super::awaiting::{open_role_context_menu, open_role_context_menu_for_element};
use css::ChannelMembers as styles;
use state::user::locale_utils::get_formatting_locale;
use state::GuildRole;
use std::rc::Rc;
use view::prelude::*;

#[component]
pub fn MemberListGroupHeader(
    group_id: Str,
    guild_role: Option<Rc<GuildRole>>,
    name: Str,
    count: u32,
    class_name: Str,
    style: Option<Style>,
) -> Node {
    let has_role = guild_role.is_some();
    let kind = if has_role {
        Attrs::new().set("role", "button").set("tabindex", 0)
    } else {
        Attrs::new().set("role", "heading").set("aria-level", 3)
    };
    let on_key_down = |event: KeyboardEvent| {
        if event.key() != "ContextMenu" && !(event.shift_key() && event.key() == "F10") {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        open_role_context_menu_for_element(event.current_target().unchecked_ref());
    };
    jsx! {
        <div
            data-member-group-id={group_id}
            className={class_name}
            style={style}
            {..kind}
            onContextMenu={has_role.then_some(|event: MouseEvent| open_role_context_menu(&event))}
            onKeyDown={has_role.then_some(on_key_down)}
            data-member-list-focus-item={has_role.then_some("true")}
            data-flx="channel.member-list-group-header"
        >
            {guild_role.map(|role| jsx! { <RoleIcon role={role} size={16} decorative={true} className={styles::groupHeaderRoleIcon} /> })}
            <span className={styles::groupHeaderLabel} data-flx="channel.member-list-group-header.label">{name}</span>
            <span className={styles::groupHeaderSeparator} data-flx="channel.member-list-group-header.separator">"—"</span>
            <span className={styles::groupHeaderCount} data-flx="channel.member-list-group-header.count">
                {base::time::local_number(count.into(), &get_formatting_locale(), "{}")}
            </span>
        </div>
    }
}
