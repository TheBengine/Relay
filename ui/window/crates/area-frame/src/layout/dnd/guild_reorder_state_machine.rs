// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/dnd/GuildReorderStateMachine.ts

use super::dnd_types::{GuildDragItem, GuildDropPosition, GuildDropResult};
use ui_base::dnd::{
    get_vertical_drop_target_height, resolve_vertical_drop_edge, resolve_vertical_drop_zone, RelativePosition,
    ResolvedVerticalDropZone, VerticalDropRect,
};
use view::Str;

#[derive(Clone, PartialEq, Debug)]
pub enum GuildReorderTarget {
    Folder { id: Str },
    TopLevelGuild { id: Str },
    /// `is_terminal`: the last one of its folder.
    FolderGuild { id: Str, folder_id: i64, is_terminal: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GuildReorderIndicator {
    Top,
    Bottom,
    Inside,
    Combine,
}

#[derive(Clone, PartialEq, Debug)]
pub struct GuildReorderIntent {
    pub indicator: GuildReorderIndicator,
    pub combine_source_guild_id: Option<Str>,
    pub result: GuildDropResult,
}

impl GuildReorderTarget {
    pub fn id(&self) -> &Str {
        match self {
            Self::Folder { id } | Self::TopLevelGuild { id } | Self::FolderGuild { id, .. } => id,
        }
    }

    fn intent(&self, indicator: GuildReorderIndicator, position: GuildDropPosition) -> GuildReorderIntent {
        let result = GuildDropResult {
            target_id: self.id().clone(),
            position,
            target_is_folder: matches!(self, Self::Folder { .. }),
            target_folder_id: match self {
                Self::FolderGuild { folder_id, .. } => Some(*folder_id),
                _ => None,
            },
        };
        GuildReorderIntent { indicator, combine_source_guild_id: None, result }
    }
    fn before(&self) -> GuildReorderIntent {
        self.intent(GuildReorderIndicator::Top, GuildDropPosition::Before)
    }
}

pub fn can_drop(item: &GuildDragItem, target: &GuildReorderTarget) -> bool {
    item.id != *target.id() && !(matches!(target, GuildReorderTarget::FolderGuild { .. }) && item.is_folder)
}

pub fn select_intent(
    item: &GuildDragItem,
    target: &GuildReorderTarget,
    client_y: f64,
    target_rect: VerticalDropRect,
) -> Option<GuildReorderIntent> {
    if !can_drop(item, target) || get_vertical_drop_target_height(target_rect) <= 0.0 {
        return None;
    }
    let is_before =
        || item.is_folder || resolve_vertical_drop_zone(client_y, target_rect, 0.25) == ResolvedVerticalDropZone::Before;
    Some(match target {
        GuildReorderTarget::Folder { .. } if is_before() => target.before(),
        GuildReorderTarget::Folder { .. } => target.intent(GuildReorderIndicator::Inside, GuildDropPosition::Inside),
        GuildReorderTarget::TopLevelGuild { .. } if is_before() => target.before(),
        GuildReorderTarget::TopLevelGuild { .. } => GuildReorderIntent {
            combine_source_guild_id: Some(item.id.clone()),
            ..target.intent(GuildReorderIndicator::Combine, GuildDropPosition::Combine)
        },
        GuildReorderTarget::FolderGuild { is_terminal, .. } => {
            if *is_terminal && resolve_vertical_drop_edge(client_y, target_rect) == RelativePosition::After {
                target.intent(GuildReorderIndicator::Bottom, GuildDropPosition::After)
            } else {
                target.before()
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::dnd_types::DragItemType;
    use super::*;

    const RECT: VerticalDropRect = VerticalDropRect { top: 100.0, bottom: 140.0 };

    fn guild(id: &'static str) -> GuildDragItem {
        GuildDragItem { kind: DragItemType::GuildItem, id: id.into(), is_folder: false, folder_id: None }
    }
    fn folder(id: i64) -> GuildDragItem {
        let name = format!("folder-{id}").into();
        GuildDragItem { kind: DragItemType::GuildFolder, id: name, is_folder: true, folder_id: Some(id) }
    }
    fn in_folder(is_terminal: bool) -> GuildReorderTarget {
        GuildReorderTarget::FolderGuild { id: "2".into(), folder_id: 7, is_terminal }
    }
    fn shown(item: &GuildDragItem, target: &GuildReorderTarget, y: f64) -> Option<(GuildReorderIndicator, GuildDropPosition)> {
        select_intent(item, target, y, RECT).map(|intent| (intent.indicator, intent.result.position))
    }

    #[test]
    fn what_cannot_be_dropped() {
        let top = GuildReorderTarget::TopLevelGuild { id: "1".into() };
        assert!(!can_drop(&guild("1"), &top) && can_drop(&guild("2"), &top) && can_drop(&folder(1), &top));
        assert!(!can_drop(&folder(1), &GuildReorderTarget::Folder { id: "folder-1".into() }));
        assert!(!can_drop(&folder(1), &in_folder(false)) && can_drop(&guild("1"), &in_folder(false)));
        assert_eq!(shown(&guild("1"), &top, 120.0), None);
        assert_eq!(select_intent(&guild("2"), &top, 100.0, VerticalDropRect { top: 5.0, bottom: 5.0 }), None);
    }

    #[test]
    fn on_a_community() {
        use {GuildDropPosition as P, GuildReorderIndicator as I};
        let top = GuildReorderTarget::TopLevelGuild { id: "1".into() };
        assert_eq!(shown(&guild("2"), &top, 109.0), Some((I::Top, P::Before)));
        assert_eq!(shown(&guild("2"), &top, 110.0), Some((I::Combine, P::Combine)));
        assert_eq!(shown(&guild("2"), &top, 400.0), Some((I::Combine, P::Combine)));
        assert_eq!(shown(&folder(3), &top, 139.0), Some((I::Top, P::Before)));
        let intent = select_intent(&guild("2"), &top, 130.0, RECT).unwrap();
        assert_eq!(intent.combine_source_guild_id, Some("2".into()));
        assert_eq!((intent.result.target_is_folder, intent.result.target_folder_id), (false, None));
    }

    #[test]
    fn on_a_folder_and_in_it() {
        use {GuildDropPosition as P, GuildReorderIndicator as I};
        let target = GuildReorderTarget::Folder { id: "folder-7".into() };
        assert_eq!(shown(&guild("2"), &target, 50.0), Some((I::Top, P::Before)));
        assert_eq!(shown(&guild("2"), &target, 139.0), Some((I::Inside, P::Inside)));
        assert_eq!(shown(&folder(3), &target, 139.0), Some((I::Top, P::Before)));
        assert!(select_intent(&guild("2"), &target, 139.0, RECT).unwrap().result.target_is_folder);
        assert_eq!(shown(&guild("1"), &in_folder(false), 139.0), Some((I::Top, P::Before)));
        assert_eq!(shown(&guild("1"), &in_folder(true), 119.0), Some((I::Top, P::Before)));
        assert_eq!(shown(&guild("1"), &in_folder(true), 120.0), Some((I::Bottom, P::After)));
        assert_eq!(select_intent(&guild("1"), &in_folder(true), 120.0, RECT).unwrap().result.target_folder_id, Some(7));
    }
}
