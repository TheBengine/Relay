// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/hooks/useHolidayClasses.ts

use super::holiday_class_utils::{active_holiday_slugs, milliseconds_until_next_local_midnight};
use std::cell::RefCell;
use std::rc::Rc;
use view::js_sys::Date;
use view::prelude::*;

const HOLIDAY_CLASS_MARKER: &str = "data-flx-holiday-class";

fn apply_holiday_classes(slugs: &[&str]) {
    let Some(root) = dom::document().document_element() else { return };
    let classes = root.class_list();
    for slug in root.get_attribute(HOLIDAY_CLASS_MARKER).unwrap_or_default().split(' ').filter(|slug| !slug.is_empty())
    {
        let _ = classes.remove_1(slug);
    }
    for slug in slugs {
        let _ = classes.add_1(slug);
    }
    for name in [HOLIDAY_CLASS_MARKER, "data-flx-holidays"] {
        let _ = if slugs.is_empty() { root.remove_attribute(name) } else { root.set_attribute(name, &slugs.join(" ")) };
    }
}

fn tick(timer: &Rc<RefCell<Option<Timer>>>) {
    let now = Date::new_0();
    apply_holiday_classes(&active_holiday_slugs(&now));
    let again = Rc::downgrade(timer);
    let next = Timer::after(milliseconds_until_next_local_midnight(&now) as i32, move || {
        // Not from inside the timer that this replaces.
        view::queue_microtask(move || {
            if let Some(timer) = again.upgrade() {
                tick(&timer);
            }
        });
    });
    timer.replace(Some(next));
}

/// The names of today's holidays as classes on `<html>`, for the user's own CSS.
pub fn use_holiday_classes() {
    use_effect((), || {
        let timer = Rc::default();
        tick(&timer);
        move || {
            timer.take();
            apply_holiday_classes(&[]);
        }
    });
}
