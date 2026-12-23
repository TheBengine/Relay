// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/shared/usePickerGridKeyboard.ts

use crate::channel::pickers::shared::use_virtual_picker_grid::Place;
use std::rc::Rc;
use ui::utils::ime_composition_utils::is_ime_composing;
use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct PickerGridKeyboard {
    pub selected: Place,
    /// How many items each row has.
    pub sections: Rc<[usize]>,
    /// What Enter picks, and whether Shift is held.
    pub on_select: Callback<(Option<Place>, bool)>,
    pub on_selection_change: Callback<(Place, bool)>,
}

/// Where an arrow key leads.
fn step(key: &str, (mut row, mut column): Place, sections: &[usize]) -> Option<Place> {
    let last_row = sections.len() as i32 - 1;
    let count = |row: i32| usize::try_from(row).ok().and_then(|row| sections.get(row)).map(|count| *count as i32);
    let last_of = |row: i32, column: i32| match count(row) {
        Some(count) if column >= count => count - 1,
        _ => column,
    };
    match key {
        "ArrowDown" if row == -1 => return Some((0, 0)),
        "ArrowDown" => {
            row = (row + 1).min(last_row);
            column = last_of(row, column);
        }
        "ArrowUp" => {
            row -= 1;
            if row < 0 {
                return Some((0, 0));
            }
            column = last_of(row, column);
        }
        "ArrowLeft" => {
            row = row.max(0);
            column -= 1;
            if column < 0 {
                row -= 1;
                if row < 0 {
                    return Some((0, 0));
                }
                column = count(row)? - 1;
            }
        }
        "ArrowRight" => {
            row = row.max(0);
            column += 1;
            if count(row).is_some_and(|count| column >= count) {
                row += 1;
                column = 0;
                if row > last_row {
                    row = last_row;
                    column = count(row)? - 1;
                }
            }
        }
        _ => return None,
    }
    Some((row, column))
}

impl PickerGridKeyboard {
    fn press(&self, key: &str, shift: bool, take: impl Fn()) {
        if self.sections.is_empty() {
            return;
        }
        match key {
            "Enter" => {
                take();
                self.on_select.call((Some((self.selected.0.max(0), self.selected.1.max(0))), shift));
            }
            "Escape" => self.on_select.call((None, false)),
            _ => {
                if let Some(place) = step(key, self.selected, &self.sections) {
                    take();
                    self.on_selection_change.call((place, true));
                }
            }
        }
    }
}

/// Arrows and Enter move through the items while the search field, or nothing, has the focus.
pub fn use_picker_grid_keyboard(keyboard: PickerGridKeyboard) -> Callback<KeyboardEvent> {
    use_effect(
        keyboard.clone(),
        with!((keyboard) move || {
            Listener::new(&dom::document(), "keydown", move |event: web::KeyboardEvent| {
                let key = event.key();
                if key.starts_with("Arrow") {
                    keyboard.press(&key, event.shift_key(), || {
                        event.prevent_default();
                        event.stop_propagation();
                    });
                }
            })
        }),
    );
    use_callback(keyboard.clone(), move |event: KeyboardEvent| {
        if !is_ime_composing(&event) {
            keyboard.press(&event.key(), event.shift_key(), || {
                event.prevent_default();
                event.stop_propagation();
            });
        }
    })
}

#[test]
fn steps() {
    let sections = [3, 1, 2];
    let go = |key: &str, from| step(key, from, &sections).unwrap_or((9, 9));
    assert_eq!([go("ArrowDown", (-1, -1)), go("ArrowDown", (0, 2)), go("ArrowDown", (2, 1))], [(0, 0), (1, 0), (2, 1)]);
    assert_eq!([go("ArrowUp", (-1, -1)), go("ArrowUp", (0, 2)), go("ArrowUp", (2, 1))], [(0, 0), (0, 0), (1, 0)]);
    assert_eq!([go("ArrowLeft", (0, 0)), go("ArrowLeft", (1, 0)), go("ArrowLeft", (-1, -1))], [(0, 0), (0, 2), (0, 0)]);
    assert_eq!(
        [go("ArrowRight", (-1, -1)), go("ArrowRight", (0, 2)), go("ArrowRight", (2, 1))],
        [(0, 0), (1, 0), (2, 1)]
    );
    assert_eq!(step("a", (0, 0), &sections), None);
}
