// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/floating-ui-react/utils/markOthers

use std::cell::RefCell;
use view::prelude::*;

const MARKER: &str = "data-base-ui-inert";
const HIDDEN: &str = "aria-hidden";

struct Marked {
    element: web::Element,
    times: u32,
    /// It was there before; it stays.
    own: bool,
}

thread_local! {
    static HIDDEN_ONES: RefCell<Vec<Marked>> = const { RefCell::new(Vec::new()) };
    static MARKED_ONES: RefCell<Vec<Marked>> = const { RefCell::new(Vec::new()) };
}
type Known = &'static std::thread::LocalKey<RefCell<Vec<Marked>>>;

/// The largest parts of the page in which none of `kept` lies.
fn outside(kept: &[web::Element]) -> Vec<web::Element> {
    fn walk(parent: &web::Element, kept: &[web::Element], found: &mut Vec<web::Element>) {
        if kept.contains(parent) {
            return;
        }
        let children = parent.children();
        for child in (0..children.length()).filter_map(|n| children.item(n)) {
            if child.tag_name().eq_ignore_ascii_case("script") {
                continue;
            }
            if kept.iter().any(|element| child.contains(Some(element))) {
                walk(&child, kept, found);
            } else {
                found.push(child);
            }
        }
    }
    let mut found = Vec::new();
    walk(&dom::body(), kept, &mut found);
    found
}

fn mark(known: Known, elements: &[web::Element], name: &str, value: &str) {
    known.with_borrow_mut(|known| {
        for element in elements {
            if let Some(marked) = known.iter_mut().find(|marked| marked.element == *element) {
                marked.times += 1;
                continue;
            }
            let own = name == HIDDEN && element.get_attribute(name).is_some_and(|value| value != "false");
            if !own {
                let _ = element.set_attribute(name, value);
            }
            known.push(Marked { element: element.clone(), times: 1, own });
        }
    });
}

fn unmark(known: Known, elements: &[web::Element], name: &str) {
    known.with_borrow_mut(|known| {
        for element in elements {
            let Some(place) = known.iter().position(|marked| marked.element == *element) else { continue };
            known[place].times -= 1;
            if known[place].times == 0 && !known.remove(place).own {
                let _ = element.remove_attribute(name);
            }
        }
    });
}

/// Marks everything beside `kept`, and hides it from screen readers if the menu is `modal`. Calling the answer undoes it.
pub fn mark_others(kept: &web::Element, modal: bool) -> impl FnOnce() + 'static {
    let mut read = vec![kept.clone()];
    let hidden = if modal {
        // Live regions go on speaking.
        if let Ok(live) = dom::body().query_selector_all("[aria-live]") {
            read.extend((0..live.length()).filter_map(|n| live.get(n)?.dyn_into().ok()));
        }
        outside(&read)
    } else {
        Vec::new()
    };
    let marked = outside(std::slice::from_ref(kept));
    mark(&HIDDEN_ONES, &hidden, HIDDEN, "true");
    mark(&MARKED_ONES, &marked, MARKER, "");
    move || {
        unmark(&MARKED_ONES, &marked, MARKER);
        unmark(&HIDDEN_ONES, &hidden, HIDDEN);
    }
}
