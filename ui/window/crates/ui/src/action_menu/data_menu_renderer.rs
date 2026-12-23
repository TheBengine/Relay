// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/DataMenuRenderer.tsx

//! Menus as tables. A group is a list of [`MenuEntry`], a menu a list of groups:
//!
//! ```ignore
//! let menu: MenuData = vec![
//!     menu_group![
//!         MenuEntry::action(tr!("Edit"), edit).icon(jsx! { <EditIcon size={20} /> }),
//!         can_pin.then(|| MenuEntry::action(tr!("Pin"), pin)),
//!     ],
//!     menu_group![MenuEntry::action(tr!("Delete"), delete).danger()],
//! ];
//! jsx! { <DataMenuRenderer groups={menu} /> }
//! ```

use super::{CheckboxItem, MenuGroup, MenuItem, MenuItemRadio, MenuItemSlider, SubMenu};
use std::ops::RangeInclusive;
use view::prelude::*;
use view::{Handler, IntoHandler};

pub type MenuData = Vec<Vec<MenuEntry>>;

/// One line of a menu. Lines are made with the functions below and refined with the methods.
#[derive(Clone, PartialEq)]
pub struct MenuEntry {
    pub id: Option<Str>,
    pub icon: Node,
    pub label: Str,
    pub danger: bool,
    pub disabled: bool,
    pub hint: Option<Str>,
    /// The keys that do the same, for actions.
    pub shortcut: Node,
    /// The menu stays open after an action.
    pub stays_open: bool,
    pub kind: MenuEntryKind,
}

#[derive(Clone)]
pub enum MenuEntryKind {
    Action(Option<Handler>),
    Submenu { entries: Vec<MenuEntry>, on_select: Option<Callback> },
    Checkbox { checked: bool, on_change: Callback<bool> },
    Radio { selected: bool, on_select: Callback },
    Slider { value: f64, range: (f64, f64), step: f64, on_change: Callback<f64>, on_format: Option<Callback<f64, Str>> },
}
impl PartialEq for MenuEntryKind {
    /// Entries are made anew for every render, so this need not be found out.
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

impl MenuEntry {
    fn new(label: impl Into<Str>, kind: MenuEntryKind) -> Self {
        let label = label.into();
        Self {
            id: None,
            icon: Node::Empty,
            label,
            danger: false,
            disabled: false,
            hint: None,
            shortcut: Node::Empty,
            stays_open: false,
            kind,
        }
    }

    /// `on_click` takes nothing or the event, like that of a button.
    pub fn action<M>(label: impl Into<Str>, on_click: impl IntoHandler<M>) -> Self {
        Self::new(label, MenuEntryKind::Action(on_click.into_handler()))
    }
    pub fn submenu(label: impl Into<Str>, entries: Vec<MenuEntry>) -> Self {
        Self::new(label, MenuEntryKind::Submenu { entries, on_select: None })
    }
    pub fn checkbox(label: impl Into<Str>, checked: bool, on_change: impl Fn(bool) + 'static) -> Self {
        Self::new(label, MenuEntryKind::Checkbox { checked, on_change: Callback::new(on_change) })
    }
    pub fn radio(label: impl Into<Str>, selected: bool, on_select: impl Fn() + 'static) -> Self {
        Self::new(label, MenuEntryKind::Radio { selected, on_select: Callback::new(move |()| on_select()) })
    }
    pub fn slider(label: impl Into<Str>, value: f64, range: RangeInclusive<f64>, on_change: impl Fn(f64) + 'static) -> Self {
        let range = (*range.start(), *range.end());
        let on_change = Callback::new(on_change);
        Self::new(label, MenuEntryKind::Slider { value, range, step: 1.0, on_change, on_format: None })
    }

    /// Only actions show one.
    pub fn icon(mut self, icon: Node) -> Self {
        self.icon = icon;
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn hint(mut self, hint: impl Into<Str>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn shortcut(mut self, keys: Node) -> Self {
        self.shortcut = keys;
        self
    }
    pub fn stays_open(mut self) -> Self {
        self.stays_open = true;
        self
    }
    /// Tells lines with the same label apart.
    pub fn id(mut self, id: impl Into<Str>) -> Self {
        self.id = Some(id.into());
        self
    }
    /// What a submenu does when its label is picked.
    pub fn on_select(mut self, run: impl Fn() + 'static) -> Self {
        if let MenuEntryKind::Submenu { on_select, .. } = &mut self.kind {
            *on_select = Some(Callback::new(move |()| run()));
        }
        self
    }
    /// The step of a slider.
    pub fn step(mut self, length: f64) -> Self {
        if let MenuEntryKind::Slider { step, .. } = &mut self.kind {
            *step = length;
        }
        self
    }
    /// How a slider writes its value.
    pub fn format(mut self, write: impl Fn(f64) -> Str + 'static) -> Self {
        if let MenuEntryKind::Slider { on_format, .. } = &mut self.kind {
            *on_format = Some(Callback::new(write));
        }
        self
    }
}

/// What `menu_group!` takes: an entry, none, or several.
pub trait IntoEntries {
    fn add_to(self, group: &mut Vec<MenuEntry>);
}
impl IntoEntries for MenuEntry {
    fn add_to(self, group: &mut Vec<MenuEntry>) {
        group.push(self);
    }
}
impl IntoEntries for Option<MenuEntry> {
    fn add_to(self, group: &mut Vec<MenuEntry>) {
        group.extend(self);
    }
}
impl IntoEntries for Vec<MenuEntry> {
    fn add_to(self, group: &mut Vec<MenuEntry>) {
        group.extend(self);
    }
}

#[macro_export]
macro_rules! menu_group {
    ($($entry:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut group = ::std::vec::Vec::new();
        $($crate::action_menu::data_menu_renderer::IntoEntries::add_to($entry, &mut group);)*
        group
    }};
}
pub use crate::menu_group;

fn draw(index: usize, entry: MenuEntry, exclude_labels: &[Str]) -> Node {
    let MenuEntry { id, icon, label, danger, disabled, hint, shortcut, stays_open, kind } = entry;
    let key: Str = format!("{label}-{index}").into();
    match kind {
        MenuEntryKind::Submenu { entries, on_select } => {
            let exclude = exclude_labels.to_vec();
            let render = move || jsx! { <DataMenuRenderer groups={vec![entries.clone()]} excludeLabels={exclude.clone()} /> };
            jsx! { <SubMenu key={key} label={label} disabled={disabled} onTriggerSelect={on_select} render={render} /> }
        }
        MenuEntryKind::Checkbox { checked, on_change } => jsx! {
            <CheckboxItem key={key} checked={checked} disabled={disabled} onCheckedChange={on_change}>{label}</CheckboxItem>
        },
        MenuEntryKind::Radio { selected, on_select } => jsx! {
            <MenuItemRadio key={key} selected={selected} onSelect={on_select} disabled={disabled}>{label}</MenuItemRadio>
        },
        MenuEntryKind::Slider { value, range, step, on_change, on_format } => jsx! {
            <MenuItemSlider key={key} label={label} value={value} minValue={range.0} maxValue={range.1} step={step}
                onChange={on_change} onFormat={on_format} />
        },
        MenuEntryKind::Action(on_click) => jsx! {
            <MenuItem key={id.unwrap_or(key)} icon={icon} onClick={on_click} danger={danger} disabled={disabled}
                hint={hint.map(|hint| jsx! { <>{hint}</> }).unwrap_or_default()} shortcut={shortcut} closeOnSelect={!stays_open}>
                {label}
            </MenuItem>
        },
    }
}

/// Labels in `exclude_labels` are left out, in submenus too, and groups with nothing left.
#[component]
pub fn DataMenuRenderer(groups: MenuData, #[default(Vec::new())] exclude_labels: Vec<Str>) -> Node {
    let keep = |entry: &MenuEntry| !exclude_labels.contains(&entry.label);
    let groups = groups.into_iter().map(|group| group.into_iter().filter(keep).collect::<Vec<_>>());
    let groups = groups.filter(|group| !group.is_empty()).enumerate().map(|(index, group)| {
        let entries = group.into_iter().enumerate().map(|(index, entry)| draw(index, entry, &exclude_labels));
        jsx! { <MenuGroup key={index}>{entries.collect::<Vec<_>>()}</MenuGroup> }
    });
    jsx! { <>{groups.collect::<Vec<_>>()}</> }
}

/// `DataMenuItemsRenderer`: the lines alone, for a group that has others too.
pub fn data_menu_items(entries: Vec<MenuEntry>, exclude_labels: &[Str]) -> Vec<Node> {
    let kept = entries.into_iter().filter(|entry| !exclude_labels.contains(&entry.label));
    kept.enumerate().map(|(index, entry)| draw(index, entry, exclude_labels)).collect()
}
