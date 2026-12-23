// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GuildsLayout.tsx`: the rail with direct messages, communities and folders.

mod dm_visibility;
mod dividers;
mod frame;
pub mod guild_folders;
mod guild_list;
mod guild_list_dm_animation;
mod guild_list_scroll;
mod guild_rail_layout_animation;
pub mod navigation_rows;
mod row_contents;
pub mod rows;
mod scroll_targets;

pub use frame::GuildsLayout;
pub use guild_list::GuildList;
