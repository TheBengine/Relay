// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/types/DndTypes.ts
//
// What is dragged in the rail. The other kinds (channels, favourites, attachments, connections,
// roles) belong to the areas that drag them.

use view::Str;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DragItemType {
    GuildItem,
    GuildFolder,
}
impl DragItemType {
    pub const fn as_str(self) -> &'static str {
        match self {
            DragItemType::GuildItem => "guild-item",
            DragItemType::GuildFolder => "guild-folder",
        }
    }
}

/// `id` is that of the community, or `folder-<id>`.
#[derive(Clone, PartialEq, Debug)]
pub struct GuildDragItem {
    pub kind: DragItemType,
    pub id: Str,
    pub is_folder: bool,
    pub folder_id: Option<i64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GuildDropPosition {
    Before,
    After,
    Inside,
    /// Both become a new folder.
    Combine,
}

#[derive(Clone, PartialEq, Debug)]
pub struct GuildDropResult {
    pub target_id: Str,
    pub position: GuildDropPosition,
    pub target_is_folder: bool,
    pub target_folder_id: Option<i64>,
}
