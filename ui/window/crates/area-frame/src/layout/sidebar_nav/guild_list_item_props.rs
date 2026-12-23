// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildListItemProps.ts

use crate::layout::dnd::dnd_types::{GuildDragItem, GuildDropResult};
use state::Guild;
use std::rc::Rc;
use view::prelude::*;

/// The row is told where what was dragged fell.
pub type OnGuildDrop = Option<Callback<(GuildDragItem, GuildDropResult)>>;
/// Called with the element of a row when it comes and `None` when it goes.
pub type ScrollTargetRef = Option<Callback<Option<web::Element>>>;

/// What `GuildListItem` was given, for the parts it is made of.
#[derive(Clone, PartialEq)]
pub struct GuildListItemProps {
    pub guild: Rc<Guild>,
    pub is_sorting_list: bool,
    pub is_selected: bool,
    pub guild_index: Option<usize>,
    pub selected_guild_index: Option<usize>,
    pub on_guild_drop: OnGuildDrop,
    pub disable_drag: bool,
    pub inside_folder_id: Option<i64>,
    pub is_last_inside_folder: bool,
    pub scroll_target_ref: ScrollTargetRef,
}
