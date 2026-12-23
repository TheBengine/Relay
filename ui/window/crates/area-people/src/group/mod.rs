// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod create_dm_modal;
pub mod create_dm_modal_utils;
pub mod group_dm_avatar;
pub mod group_dm_color_utils;
pub mod personal_notes_context_menu;
pub mod use_leave_group;

pub use create_dm_modal::CreateDMModal;
pub use create_dm_modal_utils::get_create_dm_restriction;
pub use group_dm_avatar::GroupDMAvatar;
pub use personal_notes_context_menu::PersonalNotesContextMenu;
pub use use_leave_group::leave_group;

use state::slots;
use view::prelude::*;

pub fn register() {
    slots::GROUP_DM_AVATAR.fill(|asked| jsx! { <GroupDMAvatar channel={asked.channel} size={asked.size} /> });
}
