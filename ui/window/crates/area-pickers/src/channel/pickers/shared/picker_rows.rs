// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/shared/PickerRows.ts

use base::{Id, Str};
use indexmap::IndexMap;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::guild_sticker::GuildSticker;
use state::{guild_list, guilds, selected_guild};
use std::rc::Rc;

pub type ByGuild<T> = IndexMap<Id, Vec<Rc<T>>>;

/// `==` when it is the same list, whatever is in it.
pub struct Same<T: ?Sized>(pub Rc<T>);
impl<T: ?Sized> Clone for Same<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T: ?Sized> PartialEq for Same<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl<T: ?Sized> std::ops::Deref for Same<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
impl<T> From<Vec<T>> for Same<[T]> {
    fn from(list: Vec<T>) -> Self {
        Self(list.into())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PickerHeaderRow {
    pub category: Str,
    pub name: Str,
    pub guild_id: Option<Id>,
    pub index: usize,
}

pub enum PickerRow<T> {
    Header(PickerHeaderRow),
    Items { items: Same<[Rc<T>]>, index: usize },
}
impl<T> Clone for PickerRow<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Header(row) => Self::Header(row.clone()),
            Self::Items { items, index } => Self::Items { items: items.clone(), index: *index },
        }
    }
}
impl<T> PartialEq for PickerRow<T> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Header(a), Self::Header(b)) => a == b,
            (Self::Items { items: a, index: i }, Self::Items { items: b, index: j }) => a == b && i == j,
            _ => false,
        }
    }
}
impl<T> PickerRow<T> {
    pub fn is_header(&self) -> bool {
        matches!(self, Self::Header(_))
    }
    pub fn items(&self) -> Option<&Same<[Rc<T>]>> {
        match self {
            Self::Header(_) => None,
            Self::Items { items, .. } => Some(items),
        }
    }
}

pub struct PickerSection<T> {
    pub category: Str,
    pub name: Str,
    pub items: Vec<Rc<T>>,
    pub guild_id: Option<Id>,
}

pub struct PickerRowsOptions<'a, T> {
    pub is_searching: bool,
    pub rendered: &'a [Rc<T>],
    pub favorites: &'a [Rc<T>],
    pub frequent: &'a [Rc<T>],
    pub by_guild: &'a ByGuild<T>,
    pub extra_sections: Vec<PickerSection<T>>,
    pub per_row: usize,
    pub is_collapsed: &'a dyn Fn(&str) -> bool,
    pub favorites_label: &'static str,
    pub frequent_label: &'static str,
}

fn add_items<T>(rows: &mut Vec<PickerRow<T>>, items: &[Rc<T>], per_row: usize) {
    for items in items.chunks(per_row.max(1)) {
        rows.push(PickerRow::Items { items: items.to_vec().into(), index: rows.len() });
    }
}

pub fn build_picker_rows<T>(options: PickerRowsOptions<T>) -> Vec<PickerRow<T>> {
    let mut rows = Vec::new();
    if options.is_searching {
        add_items(&mut rows, options.rendered, options.per_row);
        return rows;
    }
    let mut sections = Vec::new();
    let mut own = |category: &'static str, name: &'static str, items: &[Rc<T>]| {
        if !items.is_empty() {
            sections.push(PickerSection {
                category: category.into(),
                name: name.into(),
                items: items.to_vec(),
                guild_id: None,
            });
        }
    };
    own("favorites", options.favorites_label, options.favorites);
    own("frequently-used", options.frequent_label, options.frequent);
    sections.extend(options.by_guild.iter().map(|(guild_id, items)| PickerSection {
        category: guild_id.to_string().into(),
        name: guilds().get_guild(*guild_id).map(|guild| guild.name.clone()).unwrap_or_default(),
        items: items.clone(),
        guild_id: Some(*guild_id),
    }));
    sections.extend(options.extra_sections);
    for section in sections {
        let is_collapsed = (options.is_collapsed)(&section.category);
        let index = rows.len();
        let PickerSection { category, name, guild_id, items } = section;
        rows.push(PickerRow::Header(PickerHeaderRow { category, name, guild_id, index }));
        if !is_collapsed {
            add_items(&mut rows, &items, options.per_row);
        }
    }
    rows
}

pub trait OfGuild {
    fn of_guild(&self) -> Option<Id>;
}
impl OfGuild for FlatEmoji {
    fn of_guild(&self) -> Option<Id> {
        self.guild_id
    }
}
impl OfGuild for GuildSticker {
    fn of_guild(&self) -> Option<Id> {
        Some(self.guild_id)
    }
}

/// The community that is open comes first.
pub fn group_by_guild_in_guild_list_order<T: OfGuild>(items: &[Rc<T>]) -> ByGuild<T> {
    let mut by_guild: ByGuild<T> = IndexMap::new();
    for item in items {
        if let Some(guild_id) = item.of_guild() {
            by_guild.entry(guild_id).or_default().push(item.clone());
        }
    }
    let mut guild_ids: Vec<Id> = guild_list().guilds().iter().map(|guild| guild.id).collect();
    let selected = selected_guild().selected_guild_id();
    if let Some(index) = guild_ids.iter().position(|id| Some(*id) == selected) {
        guild_ids[..=index].rotate_right(1);
    }
    guild_ids.into_iter().filter_map(|id| Some((id, by_guild.swap_remove(&id)?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows() {
        let items: Vec<Rc<u8>> = (0..5).map(Rc::new).collect();
        let section = |category: &'static str| PickerSection {
            category: category.into(),
            name: category.into(),
            items: items.clone(),
            guild_id: None,
        };
        let build = |is_searching| {
            let rows = build_picker_rows(PickerRowsOptions {
                is_searching,
                rendered: &items,
                favorites: &items[..1],
                frequent: &[],
                by_guild: &ByGuild::new(),
                extra_sections: vec![section("people"), section("flags")],
                per_row: 2,
                is_collapsed: &|category| category == "people",
                favorites_label: "Favorited",
                frequent_label: "",
            });
            let shown = rows.iter().enumerate().map(|(at, row)| match row {
                PickerRow::Header(row) => {
                    assert_eq!(row.index, at);
                    row.name.to_string()
                }
                PickerRow::Items { items, index } => {
                    assert_eq!(*index, at);
                    items.len().to_string()
                }
            });
            shown.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(build(true), "2 2 1");
        assert_eq!(build(false), "Favorited 1 people flags 2 2 1");
    }
}
