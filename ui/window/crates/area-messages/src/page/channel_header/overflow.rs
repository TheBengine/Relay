// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelHeader.tsx and channel_header_components/HeaderOverflow.ts

//! Which buttons go into the "more" menu when the header gets narrow. The style sheet hides them, so that is what is asked.

use base::{texts, tr};
use css::ChannelHeader as styles;
use icons::{ArrowLineUpIcon, UsersIcon};
use state::slots;
use std::cell::RefCell;
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{FavoriteIcon, NotificationSettingsIcon, PinIcon};
use ui::action_menu::{MenuGroup, MenuItem};
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    PostStart,
    Threads,
    Pins,
    Notifications,
    Members,
    Favorites,
}

const KEEP_CLASSES: [&str; 10] = [
    styles::keep1, styles::keep2, styles::keep3, styles::keep4, styles::keep5,
    styles::keep6, styles::keep7, styles::keep8, styles::keep9, styles::keep10,
];
const MORE_CLASSES: [&str; 10] = [
    styles::more1, styles::more2, styles::more3, styles::more4, styles::more5,
    styles::more6, styles::more7, styles::more8, styles::more9, styles::more10,
];
/// From 2 actions on.
const SEARCH_MEDIUM_CLASSES: [&str; 11] = [
    styles::searchMedium2, styles::searchMedium3, styles::searchMedium4, styles::searchMedium5,
    styles::searchMedium6, styles::searchMedium7, styles::searchMedium8, styles::searchMedium9,
    styles::searchMedium10, styles::searchMedium11, styles::searchMedium12,
];
/// From 5 actions on.
const SEARCH_FULL_CLASSES: [&str; 11] = [
    styles::searchFull5, styles::searchFull6, styles::searchFull7, styles::searchFull8,
    styles::searchFull9, styles::searchFull10, styles::searchFull11, styles::searchFull12,
    styles::searchFull13, styles::searchFull14, styles::searchFull15,
];

/// The buttons that may give way, in the order they keep their place, after `fixed` ones that never do.
#[derive(Clone, PartialEq, Default)]
pub struct Overflow {
    pub slots: Vec<Slot>,
    pub fixed: usize,
}
impl Overflow {
    fn rank(&self) -> usize {
        self.fixed + self.slots.len()
    }
    pub fn slot_class(&self, slot: Slot) -> Str {
        let at = self.slots.iter().position(|other| *other == slot).map(|at| self.fixed + at);
        cx![styles::overflowSlot, at.and_then(|at| KEEP_CLASSES.get(at)).copied()]
    }
    pub fn more_class(&self) -> Str {
        cx![styles::overflowMore, self.rank().checked_sub(1).and_then(|at| MORE_CLASSES.get(at)).copied()]
    }
    pub fn search_classes(&self) -> Str {
        cx![SEARCH_MEDIUM_CLASSES.get(self.rank()).copied(), SEARCH_FULL_CLASSES.get(self.rank()).copied()]
    }
}

/// Where each of them stands in the page now.
#[derive(Clone, Default)]
pub struct SlotElements(Rc<RefCell<Vec<(Slot, web::Element)>>>);
impl SlotElements {
    pub fn refer(&self, slot: Slot) -> Callback<Option<web::Element>> {
        let all = self.0.clone();
        Callback::new(move |element: Option<web::Element>| {
            let mut all = all.borrow_mut();
            all.retain(|(other, _)| *other != slot);
            all.extend(element.map(|element| (slot, element)));
        })
    }
    fn get(&self, slot: Slot) -> Option<web::Element> {
        self.0.borrow().iter().find(|(other, _)| *other == slot).map(|(_, element)| element.clone())
    }
    pub fn is_hidden(&self, slot: Slot) -> bool {
        let Some(element) = self.get(slot) else { return false };
        let window = element.owner_document().and_then(|document| document.default_view());
        let style = window.and_then(|window| window.get_computed_style(&element).ok().flatten());
        style.and_then(|style| style.get_property_value("visibility").ok()).as_deref() == Some("hidden")
    }
    fn click(&self, slot: Slot) {
        let Some(element) = self.get(slot) else { return };
        view::next_frame(move || {
            let button = element.query_selector("button:not([disabled])").ok().flatten();
            if let Some(button) = button.and_then(|button| button.dyn_into::<HtmlElement>().ok()) {
                button.click();
            }
        });
    }
}

#[component]
pub fn OverflowMenu(
    hidden: Vec<Slot>,
    elements: SlotElements,
    members_label: Str,
    can_fit_member_list: bool,
    is_favorited: bool,
    on_close: Callback,
) -> Node {
    let label = |slot| match slot {
        Slot::PostStart => tr!("Jump to original post"),
        Slot::Threads => tr!("Threads"),
        Slot::Pins => tr!("Pinned messages"),
        Slot::Notifications => tr!(texts::NOTIFICATION_SETTINGS),
        Slot::Members => members_label.clone(),
        Slot::Favorites => super::favorite_label(is_favorited),
    };
    let icon = |slot| match slot {
        Slot::PostStart => jsx! {
            <ArrowLineUpIcon size={rem_from_px(16)} weight="bold" data-flx="channel.channel-header.overflow-item-icon.post-start" />
        },
        // `CreateThreadIcon`
        Slot::Threads => slots::CHANNEL_ICON.call(slots::ChannelIcon {
            size: None,
            channel: None,
            kind: base::constants::channel_constants::channel_types::PUBLIC_THREAD,
            class_name: Str::default(),
            data_flx: "ui.action-menu.context-menu-icons.create-thread-icon".into(),
        }),
        Slot::Pins => jsx! { <PinIcon /> },
        Slot::Notifications => jsx! { <NotificationSettingsIcon /> },
        Slot::Members => jsx! {
            <UsersIcon size={rem_from_px(16)} weight="fill" data-flx="channel.channel-header.overflow-item-icon.members" />
        },
        Slot::Favorites => jsx! { <FavoriteIcon filled /> },
    };
    let items = hidden.iter().map(|&slot| jsx! {
        <MenuItem
            key={format!("{slot:?}")}
            icon={icon(slot)}
            disabled={slot == Slot::Members && !can_fit_member_list}
            onClick={with!((elements, on_close) move || {
                on_close.run();
                elements.click(slot);
            })}
            data-flx="channel.channel-header.overflow-menu.menu-item"
        >
            {label(slot)}
        </MenuItem>
    });
    jsx! { <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup> }
}
