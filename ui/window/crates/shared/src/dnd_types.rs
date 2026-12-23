// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/types/DndTypes.ts
//
// What is dragged in a channel list: channels, categories and people in a voice channel. Every row
// takes all three, so they are one type.

use base::Id;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DragItemType {
    Channel,
    Category,
    VoiceParticipant,
}
impl DragItemType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Channel => "channel",
            Self::Category => "category",
            Self::VoiceParticipant => "voice-participant",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DragItem {
    pub kind: DragItemType,
    pub id: Id,
    /// `channel_types`
    pub channel_type: u32,
    pub parent_id: Option<Id>,
    pub guild_id: Id,
    /// The person, when one is dragged, and where they are now.
    pub user_id: Option<Id>,
    pub current_channel_id: Option<Id>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropPosition {
    Before,
    After,
    Inside,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropTarget {
    Channel(Id),
    /// `null-space`: above everything.
    Top,
    /// `trailing-space`: below everything.
    Bottom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DropResult {
    pub target: DropTarget,
    pub position: DropPosition,
    pub target_parent_id: Option<Id>,
}
