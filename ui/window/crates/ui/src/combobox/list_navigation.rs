// SPDX-License-Identifier: AGPL-3.0-or-later
// After useListNavigation of @base-ui/react, for a list from top to bottom whose items never get the focus themselves

use ui_base::utils::later;
use view::prelude::*;
use view::web::{Element, ScrollIntoViewOptions, ScrollLogicalPosition};

pub(super) struct NavigationOptions {
    pub enabled: bool,
    pub open: bool,
    pub is_ending: bool,
    pub count: usize,
    pub list: State<Option<Element>>,
    pub floating: Option<Element>,
    pub active: State<Option<usize>>,
    pub selected_index: State<Option<usize>>,
    /// Highlight what is chosen, or an end of the list, when it opens.
    pub focus_item_on_open: bool,
}

#[derive(Clone, PartialEq)]
pub(super) struct ListNavigation {
    list: State<Option<Element>>,
    is_pointer: Ref<bool>,
    /// On the field while the popup is open or closed; answers whether it wants to open.
    pub key_down: Callback<KeyboardEvent, bool>,
    /// On the list.
    pub list_key_down: Callback<KeyboardEvent>,
    pub item_mouse_move: Callback<usize>,
    pub item_pointer_leave: Callback<PointerEvent>,
}
impl ListNavigation {
    pub fn item(&self, index: usize) -> Option<Element> {
        item_of(self.list, index)
    }
    pub fn pointer_moved(&self) {
        self.is_pointer.set(true);
    }
}

fn item_of(list: State<Option<Element>>, index: usize) -> Option<Element> {
    untracked(|| list.get())?.children().item(index as u32)
}

pub(super) fn use_list_navigation(options: NavigationOptions) -> ListNavigation {
    let NavigationOptions { enabled, open, is_ending, count, list, floating, active, selected_index, focus_item_on_open } = options;
    let is_mounted = floating.is_some();
    let (now_active, now_selected) = (active.get(), selected_index.get());
    let index = use_ref(|| None::<usize>);
    let key = use_ref(|| None::<String>);
    let is_pointer = use_ref(|| true);
    let was_mounted = use_ref(|| false);
    let was_open = use_ref(|| open);
    let sync_focus = use_ref(|| false);
    let force_scroll = use_ref(|| false);
    let frame = use_ref(|| None::<Frame>);

    let navigate = use_latest(move |by_user: bool| {
        if (by_user || open) && !is_ending {
            active.set(index.get());
        }
    });
    let show_item = move || {
        let forced = force_scroll.get();
        let show = move || {
            let Some(item) = index.get().and_then(|index| item_of(list, index)) else { return };
            if forced || !is_pointer.get() {
                let how = ScrollIntoViewOptions::new();
                how.set_block(ScrollLogicalPosition::Nearest);
                how.set_inline(ScrollLogicalPosition::Nearest);
                item.scroll_into_view_with_scroll_into_view_options(&how);
            }
        };
        if sync_focus.get() {
            later(frame.take());
            show();
        } else {
            later(frame.replace(Some(Frame::next(move |_| show()))));
        }
    };

    use_layout_effect(open, move || {
        if !open {
            key.set(None);
        }
    });
    use_layout_effect((enabled, open, floating.clone(), now_selected), with!((navigate) move || {
        if !enabled {
            return;
        }
        if open && is_mounted {
            index.set(now_selected);
            if focus_item_on_open && now_selected.is_some() {
                force_scroll.set(true);
                navigate.call(false);
            }
        } else if was_mounted.get() {
            index.set(None);
            navigate.call(false);
        }
    }));
    use_layout_effect((enabled, open, floating, now_active), with!((navigate) move || {
        if !enabled {
            return;
        }
        if !open {
            sync_focus.set(false);
            return;
        }
        if !is_mounted {
            return;
        }
        if let Some(now) = now_active {
            if now < count {
                index.set(Some(now));
                show_item();
                force_scroll.set(false);
            }
            return;
        }
        sync_focus.set(false);
        if untracked(|| selected_index.get()).is_some() {
            return;
        }
        if was_mounted.get() {
            index.set(None);
            show_item();
        }
        let is_first = !was_open.get() || !was_mounted.get();
        if is_first && focus_item_on_open && key.with(Option::is_some) {
            view::queue_microtask(move || {
                let Some(list) = untracked(|| list.get()) else { return };
                let is_able = |item: &Element| item.get_attribute("aria-disabled").as_deref() != Some("true");
                let items = list.children();
                let mut able = (0..items.length()).filter(|n| items.item(*n).is_some_and(|item| is_able(&item)));
                let from_end = key.take().as_deref() == Some("ArrowUp");
                let found = if from_end { able.next_back() } else { able.next() };
                if found.is_some() {
                    index.set(found.map(|n| n as usize));
                    navigate.call(false);
                }
            });
        }
    }));
    use_layout_effect(Always, move || {
        was_open.set(open);
        was_mounted.set(is_mounted);
    });

    let move_by_key = with!((navigate) move |event: &KeyboardEvent| {
        is_pointer.set(false);
        sync_focus.set(true);
        if event.which() == 229 {
            return;
        }
        if now_active.is_some_and(|now| Some(now) != index.get() && now < count) {
            index.set(now_active);
        }
        let last = count.checked_sub(1);
        let next = match (event.key().as_str(), index.get()) {
            ("ArrowDown", None) => Some(0).filter(|_| last.is_some()),
            ("ArrowDown", now) if now >= last => {
                sync_focus.set(false);
                last.map(|_| 0)
            }
            ("ArrowDown", Some(now)) => Some(now + 1),
            ("ArrowUp", None | Some(0)) => {
                sync_focus.set(false);
                last
            }
            ("ArrowUp", Some(now)) => Some(now - 1),
            _ => return,
        };
        event.prevent_default();
        event.stop_propagation();
        index.set(next);
        navigate.call(true);
    });
    let key_down = use_latest(with!((move_by_key) move |event: KeyboardEvent| {
        if !enabled {
            return false;
        }
        is_pointer.set(false);
        if open {
            move_by_key(&event);
            return false;
        }
        let pressed = event.key();
        let is_arrow = matches!(pressed.as_str(), "ArrowDown" | "ArrowUp");
        if is_arrow || pressed == "Enter" || pressed == " " {
            key.set(Some(pressed));
        }
        if is_arrow {
            index.set(untracked(|| selected_index.get()).or(index.get()));
            event.prevent_default();
            event.stop_propagation();
        }
        is_arrow
    }));
    let list_key_down = use_latest(move |event: KeyboardEvent| {
        if enabled && open {
            move_by_key(&event);
        }
    });
    let item_mouse_move = use_latest(with!((navigate) move |at: usize| {
        if !enabled {
            return;
        }
        sync_focus.set(true);
        force_scroll.set(false);
        if open && (index.get() != Some(at) || untracked(|| active.get()) != Some(at)) {
            index.set(Some(at));
            navigate.call(true);
        }
    }));
    let item_pointer_leave = use_latest(move |event: PointerEvent| {
        if !enabled || !open || !is_pointer.get() || event.pointer_type() == "touch" {
            return;
        }
        sync_focus.set(true);
        let to = event.related_target().and_then(|to| to.dyn_into::<Element>().ok());
        if to.is_some_and(|to| to.parent_element() == untracked(|| list.get())) {
            return;
        }
        index.set(None);
        navigate.call(true);
    });
    ListNavigation { list, is_pointer, key_down, list_key_down, item_mouse_move, item_pointer_leave }
}
