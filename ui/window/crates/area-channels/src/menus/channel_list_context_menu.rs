// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/ChannelListContextMenu.tsx

use crate::channel::{category_create_modal, channel_create_modal};
use crate::invite::{invite_modal, invite_utils};
use base::{tr, Permissions};
use state::permissions::permission::On;
use state::user::user_guild_settings_commands::toggle_hide_muted_channels;
use state::{permission, user_guild_settings, Guild};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{CreateCategoryIcon, CreateIcon, InviteIcon};
use ui::action_menu::{CheckboxItem, MenuGroup, MenuItem};
use view::prelude::*;

/// Beside the channels.
#[component]
pub fn ChannelListContextMenu(guild: Rc<Guild>, on_close: Callback) -> Node {
    let id = guild.id;
    let invitable = invite_utils::get_invitable_channel_id(id);
    let invitable = invitable.filter(|channel| invite_utils::can_invite_to_channel(Some(*channel), Some(id)));
    let hides_muted = user_guild_settings().get_settings_for_scope(Some(id)).hide_muted_channels;
    let create_channel = with!((on_close) move || {
        on_close.run();
        channel_create_modal::open(id, None);
    });
    let create_category = with!((on_close) move || {
        on_close.run();
        category_create_modal::open(id);
    });
    jsx! {
        <>
            <MenuGroup>
                <CheckboxItem checked={hides_muted} onCheckedChange={move |_: bool| toggle_hide_muted_channels(Some(id))}>
                    {tr!("Hide muted channels")}
                </CheckboxItem>
            </MenuGroup>
            {permission().can(Permissions::MANAGE_CHANNELS, On::either(None, Some(id))).then(|| jsx! {
                <MenuGroup>
                    <MenuItem icon={jsx! { <CreateIcon /> }} onClick={create_channel}>{tr!("Create channel")}</MenuItem>
                    <MenuItem icon={jsx! { <CreateCategoryIcon /> }} onClick={create_category}>{tr!("Create category")}</MenuItem>
                </MenuGroup>
            })}
            {invitable.map(|channel| {
                let invite = move || {
                    on_close.run();
                    invite_modal::open(channel);
                };
                jsx! { <MenuGroup><MenuItem icon={jsx! { <InviteIcon /> }} onClick={invite}>{tr!("Invite people")}</MenuItem></MenuGroup> }
            })}
        </>
    }
}
