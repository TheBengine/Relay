// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useNavigationList.ts (NavigationLayout)

use rustc_hash::FxHashMap;
use std::any::Any;
use std::rc::Rc;
use ui::hooks_shared::Shared;
use view::prelude::*;

/// What a row shows. When it becomes another object under the same key, the
/// element may be a new one and the focus is looked after.
#[derive(Clone)]
pub enum FocusTargetIdentity {
    Name(&'static str),
    /// A record, or a list and a place in it.
    Object(Rc<dyn Any>, usize),
}
impl PartialEq for FocusTargetIdentity {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Name(a), Self::Name(b)) => a == b,
            (Self::Object(a, place), Self::Object(b, other_place)) => {
                std::ptr::eq(Rc::as_ptr(a).cast::<()>(), Rc::as_ptr(b).cast::<()>()) && place == other_place
            }
            _ => false,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct NavigationRow {
    pub key: Str,
    pub focusable: bool,
    pub focus_target_identity: FocusTargetIdentity,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NavigationListPosition {
    pub position: usize,
    pub set_size: usize,
}

#[derive(Default)]
pub(super) struct NavigationLayout {
    pub rows: Vec<NavigationRow>,
    row_index_by_key: FxHashMap<Str, usize>,
    pub focusable_row_indexes: Vec<usize>,
}

impl NavigationLayout {
    pub fn from_rows(source: &[NavigationRow]) -> Self {
        Self {
            rows: source.to_vec(),
            row_index_by_key: source.iter().enumerate().map(|(index, row)| (row.key.clone(), index)).collect(),
            focusable_row_indexes: (0..source.len()).filter(|index| source[*index].focusable).collect(),
        }
    }

    fn matches(&self, source: &[NavigationRow]) -> bool {
        self.rows.len() == source.len()
            && self.rows.iter().zip(source).all(|(a, b)| a.key == b.key && a.focusable == b.focusable)
    }

    pub fn index_of(&self, key: &Str) -> Option<usize> {
        self.row_index_by_key.get(key).copied()
    }

    pub fn is_focusable_row(&self, index: usize) -> bool {
        self.rows.get(index).is_some_and(|row| row.focusable)
    }

    pub fn focus_position(&self, index: usize) -> Option<usize> {
        self.focusable_row_indexes.binary_search(&index).ok()
    }

    pub fn list_position(&self, index: usize) -> Option<NavigationListPosition> {
        let position = self.focus_position(index)?;
        Some(NavigationListPosition { position: position + 1, set_size: self.focusable_row_indexes.len() })
    }

    /// The preferred row if it can have the focus, else the first that can.
    pub fn resolve_active_key(&self, preferred: Option<&Str>) -> Option<Str> {
        let preferred = preferred.filter(|key| self.index_of(key).is_some_and(|index| self.is_focusable_row(index)));
        preferred.cloned().or_else(|| Some(self.rows.get(*self.focusable_row_indexes.first()?)?.key.clone()))
    }
}

/// The same layout as long as keys and what can have the focus stay the same.
pub(super) fn use_navigation_layout(rows: &Shared<NavigationRow>) -> (Rc<NavigationLayout>, u64) {
    let owner = use_ref(|| (Rc::new(NavigationLayout::from_rows(rows)), 0u64, rows.clone()));
    let (layout, revision, source) = owner.get();
    if source == *rows {
        return (layout, revision);
    }
    let next = if layout.matches(rows) {
        (layout, revision)
    } else {
        (Rc::new(NavigationLayout::from_rows(rows)), revision + 1)
    };
    owner.set((next.0.clone(), next.1, rows.clone()));
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(list: &[(&'static str, bool)]) -> Vec<NavigationRow> {
        let row = |(key, focusable): &(&'static str, bool)| NavigationRow {
            key: (*key).into(),
            focusable: *focusable,
            focus_target_identity: FocusTargetIdentity::Name(key),
        };
        list.iter().map(row).collect()
    }

    #[test]
    fn positions_count_only_focusable_rows() {
        let layout = NavigationLayout::from_rows(&rows(&[("a", true), ("line", false), ("b", true)]));
        assert_eq!(layout.list_position(1), None);
        assert_eq!(layout.list_position(2), Some(NavigationListPosition { position: 2, set_size: 2 }));
        assert_eq!(layout.index_of(&"b".into()), Some(2));
    }

    #[test]
    fn active_key() {
        let layout = NavigationLayout::from_rows(&rows(&[("line", false), ("a", true), ("b", true)]));
        assert_eq!(layout.resolve_active_key(Some(&"b".into())), Some("b".into()));
        for key in [None, Some("line".into()), Some("gone".into())] {
            assert_eq!(layout.resolve_active_key(key.as_ref()), Some("a".into()));
        }
        assert_eq!(NavigationLayout::default().resolve_active_key(None), None);
    }

    #[test]
    fn stays_while_keys_stay() {
        let layout = NavigationLayout::from_rows(&rows(&[("a", true), ("b", true)]));
        assert!(layout.matches(&rows(&[("a", true), ("b", true)])));
        assert!(!layout.matches(&rows(&[("b", true), ("a", true)])));
        assert!(!layout.matches(&rows(&[("a", true), ("b", false)])));
    }
}
