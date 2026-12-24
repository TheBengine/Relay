// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/menu/store/MenuStore and menu/root/MenuRoot

use super::focus;
use super::hover::Hover;
use super::keys::{Moving, Typing};
use std::cell::RefCell;
use std::ops::Deref;
use std::rc::{Rc, Weak};
use ui_base::floating::{Placement, Side};
use view::prelude::*;

/// One list that is open or can be opened.
pub struct Menu {
    pub(super) parent: Option<MenuRef>,
    /// The same for a menu and everything that opens from it.
    pub(super) root_id: Str,
    pub(super) popup_id: Str,
    pub(super) open: Obs<bool>,
    pub(super) active: Obs<Option<usize>>,
    pub(super) shown_at: Obs<ShownAt>,
    /// Opened with Enter or Space: nothing may move while it opens.
    pub(super) instant: Obs<bool>,
    items: RefCell<Vec<Listed>>,
    items_changed: Obs<u32>,
    pub(super) popup: RefCell<Option<HtmlElement>>,
    pub(super) positioner: RefCell<Option<HtmlElement>>,
    pub(super) portal: RefCell<Option<HtmlElement>>,
    pub(super) trigger: RefCell<Option<HtmlElement>>,
    /// The kind of event that opened it.
    pub(super) opened_by: RefCell<Option<String>>,
    pub(super) moving: Moving,
    pub(super) typing: Typing,
    pub(super) hover: Hover,
    submenus: RefCell<Vec<Weak<Menu>>>,
    /// Told when a menu without a parent wants to close.
    pub(super) on_close: RefCell<Option<Callback>>,
}

struct Listed {
    element: HtmlElement,
    label: Str,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct ShownAt {
    pub placement: Placement,
    pub anchor_hidden: bool,
}

/// Shared; equal when it is the same menu.
#[derive(Clone)]
pub struct MenuRef(Rc<Menu>);
impl PartialEq for MenuRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Deref for MenuRef {
    type Target = Menu;
    fn deref(&self) -> &Menu {
        &self.0
    }
}

/// As Base UI makes them for menus and their lines.
pub(super) fn use_menu_id() -> Str {
    format!("base-ui-{}", use_id()).into()
}

pub(super) static MENU: Context<Option<MenuRef>> = Context::new(|| None);

impl MenuRef {
    pub(super) fn new(parent: Option<MenuRef>, id: &Str, root_id: Str) -> Self {
        let placement = if parent.is_some() { Placement::RIGHT_START } else { Placement::BOTTOM_START };
        Self(Rc::new(Menu {
            root_id: parent.as_ref().map_or(root_id, |parent| parent.root_id.clone()),
            popup_id: id.clone(),
            open: Obs::new(parent.is_none()),
            parent,
            active: Obs::new(None),
            shown_at: Obs::new(ShownAt { placement, anchor_hidden: false }),
            instant: Obs::new(false),
            items: RefCell::default(),
            items_changed: Obs::new(0),
            popup: RefCell::default(),
            positioner: RefCell::default(),
            portal: RefCell::default(),
            trigger: RefCell::default(),
            opened_by: RefCell::default(),
            moving: Moving::default(),
            typing: Typing::default(),
            hover: Hover::default(),
            submenus: RefCell::default(),
            on_close: RefCell::default(),
        }))
    }

    pub(super) fn downgrade(&self) -> Weak<Menu> {
        Rc::downgrade(&self.0)
    }
    pub(super) fn upgrade(menu: &Weak<Menu>) -> Option<Self> {
        menu.upgrade().map(Self)
    }

    /// Opens a submenu; `kind` is that of the event which asked for it.
    pub(super) fn open_by(&self, kind: String, instant: bool) {
        self.opened_by.replace(Some(kind));
        self.instant.set(instant);
        self.open.set(true);
    }

    /// Asks a menu to close. A root only tells its owner.
    pub(super) fn close(&self) {
        if !self.is_open() {
            return;
        }
        if self.parent.is_none() {
            let on_close = self.on_close.borrow().clone();
            if let Some(on_close) = on_close {
                on_close.run();
            }
            return;
        }
        for submenu in self.open_submenus() {
            submenu.close();
        }
        self.open.set(false);
        self.opened_by.take();
        self.active.set(None);
        self.moving.closed();
        self.typing.reset();
        self.closed_for_hover();
    }

    pub(super) fn all_submenus(&self) -> Vec<MenuRef> {
        self.submenus.borrow().iter().filter_map(Self::upgrade).collect()
    }
    pub(super) fn open_submenus(&self) -> Vec<MenuRef> {
        self.all_submenus().into_iter().filter(|menu| menu.is_open()).collect()
    }

    /// This submenu is on the page now: only one is open next to it, and the pointer no longer closes the parent.
    pub(super) fn opened(&self) {
        let Some(parent) = &self.parent else { return };
        for other in parent.open_submenus() {
            if other != *self {
                other.close();
            }
        }
        parent.set_hover_enabled(false);
    }

    pub(super) fn made(&self) {
        if let Some(parent) = &self.parent {
            let mut submenus = parent.submenus.borrow_mut();
            submenus.retain(|menu| menu.strong_count() > 0);
            submenus.push(self.downgrade());
        }
    }
    pub(super) fn gone(&self) {
        if let Some(parent) = &self.parent {
            parent.submenus.borrow_mut().retain(|menu| !std::ptr::eq(menu.as_ptr(), Rc::as_ptr(&self.0)));
        }
    }
}

impl Menu {
    pub(super) fn is_open(&self) -> bool {
        rx::untracked(|| self.open.get())
    }
    pub(super) fn active_now(&self) -> Option<usize> {
        rx::untracked(|| self.active.get())
    }

    // ---- the list ----

    pub(super) fn add_item(&self, element: &HtmlElement, label: Str) {
        let mut items = self.items.borrow_mut();
        items.retain(|item| item.element != *element);
        // Items come in the order of the page almost always; then the last place is right.
        let place = items.iter().rposition(|item| focus::follows(&item.element, element)).map_or(0, |before| before + 1);
        items.insert(place, Listed { element: element.clone(), label });
        drop(items);
        self.items_changed.update(|n| *n = n.wrapping_add(1));
    }
    pub(super) fn remove_item(&self, element: &HtmlElement) {
        self.items.borrow_mut().retain(|item| item.element != *element);
        self.items_changed.update(|n| *n = n.wrapping_add(1));
    }

    pub(super) fn item(&self, index: usize) -> Option<HtmlElement> {
        self.items.borrow().get(index).map(|item| item.element.clone())
    }
    pub(super) fn index_of(&self, element: &web::Element) -> Option<usize> {
        self.items.borrow().iter().position(|item| *item.element == *element)
    }
    pub(super) fn elements(&self) -> Vec<HtmlElement> {
        self.items.borrow().iter().map(|item| item.element.clone()).collect()
    }
    pub(super) fn labels(&self) -> Vec<Str> {
        self.items.borrow().iter().map(|item| item.label.clone()).collect()
    }

    /// Follows the highlight and the list.
    pub(super) fn is_highlighted(&self, element: Option<&HtmlElement>) -> bool {
        let (active, _) = (self.active.get(), self.items_changed.get());
        active.is_some() && active == element.and_then(|element| self.index_of(element))
    }

    /// Whether `node` lies in the menu or in one that opened from it.
    pub(super) fn holds(&self, node: Option<&web::Node>) -> bool {
        node.is_some() && self.positioner.borrow().as_ref().is_some_and(|positioner| positioner.contains(node))
    }
}

/// `inline-end` and the like: what `data-side` says of a submenu.
pub(super) fn logical_side(side: Side, rtl: bool) -> &'static str {
    match (side, rtl) {
        (Side::Top, _) => "top",
        (Side::Bottom, _) => "bottom",
        (Side::Right, false) | (Side::Left, true) => "inline-end",
        (Side::Left, false) | (Side::Right, true) => "inline-start",
    }
}

pub(super) fn is_rtl() -> bool {
    dom::document().document_element().and_then(|root| root.get_attribute("dir")).as_deref() == Some("rtl")
}
