// SPDX-License-Identifier: AGPL-3.0-or-later

//! The roles of a community. Left out, because Relay's roles have none of it: icons, the order in the member list
//! ("hoist order"), "show separately", "allow mentions" and roles that members give themselves.

pub mod guild_roles_tab;
mod role_actions;
pub mod role_editor;
mod role_item;
mod role_move_operation;
mod role_reorder_state_machine;
mod role_sidebar;
mod roles_model;
