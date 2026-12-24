// SPDX-License-Identifier: AGPL-3.0-or-later

//! The menu of a right click on somebody in a call.

mod move_to_channel_submenu;
mod participant_data;
mod participant_moderation;
mod relay_voice_member_menu_items;
mod screen_share_preview_info_modal;
mod stream_menu;
mod voice_participant_context_menu;
mod voice_participant_menu_items;

pub use stream_menu::copy_voice_diagnostics;
pub use voice_participant_context_menu::*;
pub use voice_participant_menu_items::voice_participant_menu_item;
