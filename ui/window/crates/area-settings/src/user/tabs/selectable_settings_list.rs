// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/components/SelectableSettingsList.tsx

//! A list of which several can be marked with Shift, a click, or Ctrl+A.

use css::SelectableSettingsList as styles;
use icons::CheckIcon;
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub struct SelectableSettingsList {
    /// In the order they were marked.
    selected: State<Vec<Str>>,
    last_toggled: State<Option<usize>>,
    item_ids: Ref<Vec<Str>>,
}

impl SelectableSettingsList {
    pub fn selected_ids(self) -> Vec<Str> {
        self.selected.get()
    }
    pub fn is_selected(self, id: &Str) -> bool {
        self.selected.with(|selected| selected.contains(id))
    }
    pub fn selection_mode(self) -> bool {
        self.selected.with(|selected| !selected.is_empty())
    }
    pub fn clear_selection(self) {
        self.selected.set(Vec::new());
        self.last_toggled.set(None);
    }

    /// `is_shift_select`: everything between this one and the last one.
    pub fn toggle_selection(self, id: &Str, index: usize, is_shift_select: bool) {
        let last = rx::untracked(|| self.last_toggled.get()).filter(|_| is_shift_select);
        let ids = self.item_ids.get();
        self.selected.update(|selected| toggle(selected, &ids, id, index, last));
        self.last_toggled.set(Some(index));
    }

    /// `selectOnShiftClick` and `selectOnShiftActivation`: true when it was that.
    pub fn select_on_shift(self, shift_key: bool, id: &Str, index: Option<usize>) -> bool {
        let Some(index) = index.filter(|_| shift_key) else { return false };
        self.toggle_selection(id, index, false);
        true
    }

    /// `getSelectableItemProps`
    pub fn item_props(self, id: &Str, index: usize) -> Attrs {
        let id = id.clone();
        let is_selected = self.is_selected(&id);
        let on_click = with!((id) move |e: MouseEvent| self.toggle_selection(&id, index, e.shift_key()));
        let on_key_down = with!((id) move |e: KeyboardEvent| {
            if is_keyboard_activation_key(&e.key()) {
                e.prevent_default();
                self.toggle_selection(&id, index, e.shift_key());
            }
        });
        Attrs::new()
            .on("click", on_click)
            .on("keydown", on_key_down)
            .set("role", "checkbox")
            .set("aria-checked", if is_selected { "true" } else { "false" })
            .set("tabindex", "0")
    }
}

fn toggle(selected: &mut Vec<Str>, ids: &[Str], id: &Str, index: usize, last: Option<usize>) {
    let should_add = !selected.contains(id);
    let one = std::slice::from_ref(id);
    let changed = match last {
        Some(last) => ids.get(last.min(index)..=last.max(index).min(ids.len().saturating_sub(1))).unwrap_or(one),
        None => one,
    };
    if should_add {
        let new: Vec<Str> = changed.iter().filter(|id| !selected.contains(id)).cloned().collect();
        selected.extend(new);
    } else {
        selected.retain(|id| !changed.contains(id));
    }
}

fn is_editable_target(target: Option<web::Element>) -> bool {
    let Some(target) = target.and_then(|target| target.dyn_into::<HtmlElement>().ok()) else { return false };
    target.is_content_editable() || matches!(target.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
}

pub fn use_selectable_settings_list(item_ids: Vec<Str>) -> SelectableSettingsList {
    let list = SelectableSettingsList { selected: use_state(Vec::new), last_toggled: use_state(|| None), item_ids: use_ref(Vec::new) };
    list.item_ids.set(item_ids.clone());
    use_effect(item_ids.clone(), with!((item_ids) move || {
        let selected = rx::untracked(|| list.selected.get());
        if !selected.iter().all(|id| item_ids.contains(id)) {
            list.selected.update(|selected| selected.retain(|id| item_ids.contains(id)));
        }
    }));
    let is_empty = !list.selection_mode();
    use_effect(is_empty, move || {
        if is_empty {
            list.last_toggled.set(None);
        }
    });
    use_effect(item_ids.clone(), move || {
        Listener::new(&dom::window(), "keydown", move |e: web::KeyboardEvent| {
            let is_select_all = e.key().eq_ignore_ascii_case("a") && !e.alt_key() && !e.shift_key() && e.ctrl_key() && !e.meta_key();
            let target = e.target().and_then(|target| target.dyn_into::<web::Element>().ok());
            if item_ids.is_empty() || !is_select_all || is_editable_target(target) {
                return;
            }
            e.prevent_default();
            list.selected.set(item_ids.clone());
            list.last_toggled.set(Some(item_ids.len() - 1));
        })
    });
    list
}

#[component]
pub fn SelectionCheckbox(checked: bool) -> Node {
    jsx! {
        <div className={cx![styles::checkbox, if checked { styles::checkboxChecked } else { styles::checkboxUnchecked }]}
            data-flx="user.selectable-settings-list.selection-checkbox.checkbox">
            {checked.then(|| jsx! {
                <CheckIcon className={styles::checkIcon} data-flx="user.selectable-settings-list.selection-checkbox.check-icon" />
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_marks_and_clears_what_stands_between() {
        let ids: Vec<Str> = ["a", "b", "c", "d"].map(Str::Static).into();
        let mut selected = Vec::new();
        toggle(&mut selected, &ids, &ids[0], 0, None);
        toggle(&mut selected, &ids, &ids[2], 2, Some(0));
        assert_eq!(selected, ["a", "b", "c"]);
        toggle(&mut selected, &ids, &ids[1], 1, Some(2));
        assert_eq!(selected, ["a"]);
        toggle(&mut selected, &ids, &ids[0], 0, None);
        assert!(selected.is_empty());
    }
}
