// SPDX-License-Identifier: AGPL-3.0-or-later

//! Every use the rail makes of `sidebar_nav`, in one place.

use crate::awaiting::rail::GuildFolder;
use crate::layout::sidebar_nav::{
    AddGuildButton, FavoritesButton, FluxerButton, GuildFolderItem, GuildListDMItem, GuildListItem,
};
use base::Id;
use rustc_hash::FxHashMap;
use state::{Channel, Guild};
use std::rc::Rc;
use view::prelude::*;
use view::web::Element;

pub type ScrollTargetRef = Callback<Option<Element>>;
pub use crate::layout::dnd::dnd_types::{DragItemType, GuildDragItem, GuildDropPosition, GuildDropResult};
pub type OnGuildDrop = Callback<(GuildDragItem, GuildDropResult)>;

pub fn fluxer_button() -> Node {
    jsx! { <FluxerButton /> }
}

pub fn favorites_button() -> Node {
    jsx! { <FavoritesButton /> }
}

pub fn add_guild_button() -> Node {
    jsx! { <AddGuildButton /> }
}

/// `HelpButton`: Relay has no help page to open, so its row is there and empty.
pub fn help_button() -> Node {
    Node::Empty
}

pub struct GuildItem {
    pub is_sorting_list: bool,
    pub guild: Rc<Guild>,
    pub is_selected: bool,
    pub guild_index: Option<usize>,
    pub selected_guild_index: Option<usize>,
    /// `None` for those only visited, which cannot be dragged either.
    pub on_guild_drop: Option<OnGuildDrop>,
    pub scroll_target_ref: ScrollTargetRef,
}

pub fn guild_list_item(item: GuildItem) -> Node {
    jsx! {
        <GuildListItem
            isSortingList={item.is_sorting_list}
            guild={item.guild}
            isSelected={item.is_selected}
            guildIndex={item.guild_index}
            selectedGuildIndex={item.selected_guild_index}
            disableDrag={item.on_guild_drop.is_none()}
            onGuildDrop={item.on_guild_drop}
            insideFolderId={None::<i64>}
            isLastInsideFolder={false}
            scrollTargetRef={item.scroll_target_ref}
        />
    }
}

pub struct FolderItem {
    pub folder: Rc<GuildFolder>,
    pub guilds: Vec<Rc<Guild>>,
    pub is_selected: bool,
    pub is_sorting_list: bool,
    pub on_guild_drop: OnGuildDrop,
    pub guild_navigation_indexes: Rc<FxHashMap<Id, usize>>,
    pub selected_guild_index: Option<usize>,
    /// `guild-<id>` or `folder-<id>` to the `ref` of its element.
    pub register_scroll_target: Callback<Str, ScrollTargetRef>,
}

pub fn guild_folder_item(item: FolderItem) -> Node {
    jsx! {
        <GuildFolderItem
            folder={item.folder}
            guilds={item.guilds}
            isSelected={item.is_selected}
            isSortingList={item.is_sorting_list}
            onGuildDrop={item.on_guild_drop}
            guildNavigationIndexes={item.guild_navigation_indexes}
            selectedGuildIndex={item.selected_guild_index}
            registerScrollTarget={item.register_scroll_target}
        />
    }
}

pub struct DMItem {
    pub channel: Rc<Channel>,
    pub is_selected: bool,
    pub on_hover_start: Callback<Id>,
    pub on_hover_end: Callback<Id>,
    pub voice_call_active: bool,
}

pub fn dm_list_item(item: DMItem) -> Node {
    jsx! {
        <GuildListDMItem
            channel={item.channel}
            isSelected={item.is_selected}
            onHoverStart={item.on_hover_start}
            onHoverEnd={item.on_hover_end}
            voiceCallActive={item.voice_call_active}
        />
    }
}
