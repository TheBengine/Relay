// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod add_friends_to_group_modal;
pub mod add_friends_to_group_modal_utils;
mod awaiting;
pub mod change_group_dm_nickname_modal;
pub mod close_dm_confirmation;
pub mod copy_link_section;
pub mod create_dm_modal;
pub mod create_dm_modal_utils;
pub mod duplicate_group_confirm_modal;
pub mod edit_group_modal;
pub mod friend_selector;
pub mod group_dm_avatar;
pub use shared::group_dm_color_utils;
pub mod group_invites_modal;
pub mod leave_confirm_modal;
pub mod menus;
pub mod unaddable_recipients_confirm_modal;
pub mod use_edit_group_form;
pub mod use_leave_group;

pub use create_dm_modal::CreateDMModal;
pub use create_dm_modal_utils::get_create_dm_restriction;
pub use group_dm_avatar::GroupDMAvatar;
pub use menus::personal_notes_context_menu::PersonalNotesContextMenu;
pub use use_leave_group::leave_group;

use menus::dm_context_menu::DMContextMenu;
use menus::dm_menu_items::MuteDMMenuItem;
use menus::group_dm_context_menu::{GroupDMContextMenu, GroupDMMemberContextMenu};
use state::slots;
use state::user::account_tier_prompt::prompt_for_account_tier;
use ui::commands::modal_commands;
use ui::dialogs::alerts::show_dm_action_error_modal;
use view::prelude::*;

pub fn register() {
    slots::GROUP_DM_AVATAR.fill(|asked| jsx! { <GroupDMAvatar channel={asked.channel} size={asked.size} disable_status_indicator={asked.hides_status} /> });
    slots::DM_CONTEXT_MENU.fill(|asked| jsx! { <DMContextMenu channel={asked.about.0} recipient={asked.about.1} onClose={asked.on_close} /> });
    slots::GROUP_DM_CONTEXT_MENU.fill(|asked| jsx! { <GroupDMContextMenu channel={asked.about} onClose={asked.on_close} /> });
    slots::GROUP_DM_MEMBER_CONTEXT_MENU
        .fill(|asked| jsx! { <GroupDMMemberContextMenu userId={asked.about.0} channelId={asked.about.1} onClose={asked.on_close} /> });
    slots::OPEN_CREATE_DM.fill(|()| modal_commands::push(|| jsx! { <CreateDMModal /> }));
    slots::DM_ACTION_ERROR.fill(|error| {
        if !prompt_for_account_tier(&error, None) {
            show_dm_action_error_modal(error.code.as_deref(), error.message.clone());
        }
    });
    slots::OPEN_CREATE_GROUP_DM.fill(|channel| modal_commands::push(move || jsx! {
        <CreateDMModal
            initialSelectedUserIds={channel.recipient_ids.to_vec()}
            duplicateExcludeChannelId={channel.is_group_dm().then_some(channel.id)}
        />
    }));
    slots::EDIT_GROUP.fill(edit_group_modal::open_edit_group);
    slots::ADD_FRIENDS_TO_GROUP.fill(add_friends_to_group_modal::open_add_friends_to_group);
    slots::CHANGE_GROUP_NICKNAME.fill(|(group, user)| change_group_dm_nickname_modal::open_change_group_dm_nickname(group, user));
    slots::MUTE_DM_MENU_ITEM.fill(|asked| jsx! { <MuteDMMenuItem channel={asked.about} onClose={asked.on_close} /> });
    slots::LEAVE_GROUP.fill(leave_group);
    slots::CLOSE_DM.fill(|(channel_id, name)| close_dm_confirmation::show_close_dm_confirmation(channel_id, name));
}
