// SPDX-License-Identifier: AGPL-3.0-or-later

//! Every use the rail makes of `sidebar_nav` and `dnd_types`, in one place. `standing_in`
//! goes when those are there; then the names come from them and nothing else changes.

use crate::awaiting::rail::GuildFolder;
use base::Id;
use rustc_hash::FxHashMap;
use standing_in::{AddGuildButton, DMListItem, FavoritesButton, FluxerButton, GuildFolderItem, GuildListItem};
pub use standing_in::{GuildDragItem, GuildDropPosition, GuildDropResult};
use state::{Channel, Guild};
use std::rc::Rc;
use view::prelude::*;
use view::web::Element;

pub type ScrollTargetRef = Callback<Option<Element>>;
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
    pub guilds: Rc<[Rc<Guild>]>,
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
        <DMListItem
            channel={item.channel}
            isSelected={item.is_selected}
            onHoverStart={item.on_hover_start}
            onHoverEnd={item.on_hover_end}
            voiceCallActive={item.voice_call_active}
        />
    }
}

mod standing_in {
    use super::*;

    /// layout/dnd/dnd_types.rs
    #[derive(Clone, PartialEq, Debug)]
    pub struct GuildDragItem {
        /// The id of a community, or `folder-<id>`.
        pub id: Str,
        pub is_folder: bool,
        pub folder_id: Option<i64>,
    }

    /// layout/dnd/dnd_types.rs, with `RelativePosition` and `DropPlacement`
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum GuildDropPosition {
        Before,
        After,
        Inside,
        Combine,
    }

    /// layout/dnd/dnd_types.rs
    #[derive(Clone, PartialEq, Debug)]
    pub struct GuildDropResult {
        pub target_id: Str,
        pub position: GuildDropPosition,
        pub target_is_folder: bool,
        pub target_folder_id: Option<i64>,
    }

    #[component]
    pub fn FluxerButton() -> Node {
        Node::Empty
    }

    #[component]
    pub fn FavoritesButton() -> Node {
        Node::Empty
    }

    #[component]
    pub fn AddGuildButton() -> Node {
        Node::Empty
    }

    #[component]
    pub fn GuildListItem(
        is_sorting_list: bool,
        guild: Rc<Guild>,
        is_selected: bool,
        guild_index: Option<usize>,
        selected_guild_index: Option<usize>,
        on_guild_drop: Option<OnGuildDrop>,
        disable_drag: bool,
        inside_folder_id: Option<i64>,
        is_last_inside_folder: bool,
        scroll_target_ref: Option<ScrollTargetRef>,
    ) -> Node {
        let _ = (is_sorting_list, is_selected, guild_index, selected_guild_index, on_guild_drop);
        let _ = (disable_drag, inside_folder_id, is_last_inside_folder);
        jsx! { <div ref={scroll_target_ref} data-guild-id={guild.id.to_string()} /> }
    }

    #[component]
    pub fn GuildFolderItem(
        folder: Rc<GuildFolder>,
        guilds: Rc<[Rc<Guild>]>,
        is_selected: bool,
        is_sorting_list: bool,
        on_guild_drop: OnGuildDrop,
        guild_navigation_indexes: Rc<FxHashMap<Id, usize>>,
        selected_guild_index: Option<usize>,
        register_scroll_target: Callback<Str, ScrollTargetRef>,
    ) -> Node {
        let _ = (folder, guilds, is_selected, is_sorting_list, on_guild_drop);
        let _ = (guild_navigation_indexes, selected_guild_index, register_scroll_target);
        Node::Empty
    }

    #[component]
    pub fn DMListItem(
        channel: Rc<Channel>,
        is_selected: bool,
        on_hover_start: Callback<Id>,
        on_hover_end: Callback<Id>,
        voice_call_active: bool,
    ) -> Node {
        let _ = (channel, is_selected, on_hover_start, on_hover_end, voice_call_active);
        Node::Empty
    }
}
