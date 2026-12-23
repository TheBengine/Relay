// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/utils/JumpSections.ts

use super::focusable_elements::{is_focusable, is_hidden_from_user, is_tabbable, listed, FOCUSABLE_SELECTOR};
use crate::state::keyboard_mode;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::js_sys::WeakMap;
use view::prelude::*;
use view::web::Element;

/// A part of the window that F6 goes to; the element carries `data-jump-section={JumpSection::Messages.name()}`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JumpSection {
    Communities,
    Channels,
    UserArea,
    Messages,
    Composer,
    SidePanel,
}
impl JumpSection {
    /// In the order they are gone through.
    const ALL: [Self; 6] =
        [Self::Communities, Self::Channels, Self::UserArea, Self::Messages, Self::Composer, Self::SidePanel];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Communities => "communities",
            Self::Channels => "channels",
            Self::UserArea => "user-area",
            Self::Messages => "messages",
            Self::Composer => "composer",
            Self::SidePanel => "side-panel",
        }
    }
}

const ATTRIBUTE: &str = "data-jump-section";
const SELECTOR: &str = "[data-jump-section]";
const ENTRY_SELECTOR: &str = "[data-jump-section-entry]";
const SELECTED_ITEM_SELECTOR: &str = "[aria-current=\"page\"], [aria-selected=\"true\"]";

struct FocusHandler {
    id: u32,
    element: Element,
    run: Rc<dyn Fn() -> bool>,
}

thread_local! {
    static FOCUS_HANDLERS: RefCell<Vec<FocusHandler>> = const { RefCell::new(Vec::new()) };
    static NEXT_ID: Cell<u32> = const { Cell::new(0) };
    static LAST_FOCUSED: WeakMap = WeakMap::new();
}

/// `handler` focuses something inside `element` and answers whether it did; asked before anything
/// is searched. An effect answers what this answers, which takes the handler away again.
pub fn register_jump_section_focus_handler(element: &Element, handler: impl Fn() -> bool + 'static) -> impl FnOnce() {
    let id = NEXT_ID.replace(NEXT_ID.get().wrapping_add(1));
    let handler = FocusHandler { id, element: element.clone(), run: Rc::new(handler) };
    let _old = FOCUS_HANDLERS.with_borrow_mut(|handlers| {
        match handlers.iter_mut().find(|known| known.element == handler.element) {
            Some(known) => Some(std::mem::replace(known, handler)),
            None => {
                handlers.push(handler);
                None
            }
        }
    });
    move || {
        let _gone = FOCUS_HANDLERS.with_borrow_mut(|handlers| {
            let place = handlers.iter().position(|known| known.id == id)?;
            Some(handlers.remove(place))
        });
    }
}

fn find_focusable_within(root: &Element, fits: fn(&Element) -> bool) -> Option<HtmlElement> {
    if fits(root) {
        return Some(root.clone().unchecked_into());
    }
    listed(root.query_selector_all(FOCUSABLE_SELECTOR)).into_iter().find(|element| fits(element))
}

fn rank(section: &Element) -> usize {
    let name = section.get_attribute(ATTRIBUTE);
    JumpSection::ALL.iter().position(|known| Some(known.name()) == name.as_deref()).unwrap_or(JumpSection::ALL.len())
}

fn collect() -> Vec<HtmlElement> {
    let mut sections = listed(dom::document().query_selector_all(SELECTOR));
    sections.retain(|section| {
        !is_hidden_from_user(section)
            && !section.parent_element().is_some_and(|parent| matches!(parent.closest(SELECTOR), Ok(Some(_))))
    });
    sections.sort_by_key(|section| rank(section));
    sections
}

fn resolve_target(section: &HtmlElement) -> Option<HtmlElement> {
    if let Ok(Some(entry)) = section.query_selector(ENTRY_SELECTOR) {
        if let Some(target) = find_focusable_within(&entry, is_focusable) {
            return Some(target);
        }
    }
    let selected = listed(section.query_selector_all(SELECTED_ITEM_SELECTOR));
    if let Some(target) = selected.iter().find_map(|selected| find_focusable_within(selected, is_focusable)) {
        return Some(target);
    }
    let remembered = LAST_FOCUSED.with(|last| last.get(section)).dyn_into::<HtmlElement>().ok();
    remembered
        .filter(|last| last.is_connected() && section.contains(Some(last)) && is_focusable(last))
        .or_else(|| find_focusable_within(section, is_tabbable))
}

fn focus_section(section: &HtmlElement) -> bool {
    let handlers: Vec<_> = FOCUS_HANDLERS.with_borrow(|handlers| {
        handlers.iter().filter(|known| section.contains(Some(&known.element))).map(|known| known.run.clone()).collect()
    });
    if handlers.iter().any(|handler| handler()) {
        return true;
    }
    let Some(target) = resolve_target(section) else { return false };
    let _ = target.focus();
    let active = dom::document().active_element();
    active.is_some() && target.contains(active.as_deref())
}

pub fn focus_jump_section(name: JumpSection) -> bool {
    let Some(section) = collect().into_iter().find(|one| one.get_attribute(ATTRIBUTE).as_deref() == Some(name.name()))
    else {
        return false;
    };
    keyboard_mode().enter(false);
    focus_section(&section)
}

/// In the next frame and after 300 ms: when nothing has the focus any more, this part gets it.
pub fn focus_jump_section_if_focus_lost(name: JumpSection) {
    let focus_if_lost = move || {
        let active = dom::document().active_element();
        if active.is_none_or(|active| Some(&active) == dom::body().dyn_ref() || !active.is_connected()) {
            focus_jump_section(name);
        }
    };
    let frame = Rc::new(RefCell::new(None));
    let kept = frame.clone();
    *frame.borrow_mut() = Some(Frame::next(move |_| {
        focus_if_lost();
        kept.take();
    }));
    view::set_timeout(300, focus_if_lost);
}

pub fn move_to_adjacent_jump_section(forward: bool) -> bool {
    let sections = collect();
    if sections.is_empty() {
        return false;
    }
    keyboard_mode().enter(false);
    let current = dom::document().active_element().and_then(|active| active.closest(SELECTOR).ok().flatten());
    let place = current
        .as_ref()
        .and_then(|current| sections.iter().position(|section| section.contains(Some(current))));
    let mut order: Vec<&HtmlElement> = sections.iter().collect();
    if let Some(place) = place {
        // From the next one around to the present one.
        order.rotate_left((place + usize::from(forward)) % sections.len());
    }
    if !forward {
        order.reverse();
    }
    order.into_iter().any(|section| Some(section.as_ref()) != current.as_ref() && focus_section(section))
}

/// Remembers in each part what had the focus last. Until dropped.
pub fn install_jump_section_focus_memory() -> Listener {
    Listener::with(&dom::document(), "focusin", Listen::CAPTURE, |event: web::FocusEvent| {
        let Some(target) = event.target().and_then(|target| target.dyn_into::<HtmlElement>().ok()) else { return };
        if let Ok(Some(section)) = target.closest(SELECTOR) {
            LAST_FOCUSED.with(|last| last.set(&section, &target));
        }
    })
}
