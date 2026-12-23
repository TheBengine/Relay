// SPDX-License-Identifier: AGPL-3.0-or-later
// After markOthers of @floating-ui/react (from the npm package aria-hidden)

use super::elements::document_of;
use super::interactions::INERT as MARKER;
use super::tabbable::listed;
use std::cell::RefCell;
use view::web::Element;

/// How often something was hidden. Forgotten when nothing hides anything any more.
#[derive(Default)]
struct Hidden {
    locks: u32,
    by_attribute: Vec<(Element, &'static str, u32)>,
    marked: Vec<(Element, u32)>,
    /// They were hidden before and stay so.
    before: Vec<Element>,
}
thread_local! {
    static HIDDEN: RefCell<Hidden> = RefCell::default();
}

impl Hidden {
    fn hide(&mut self, element: &Element, attribute: &'static str) {
        let was_hidden = element.get_attribute(attribute).is_some_and(|value| value != "false");
        let is_first = match self.by_attribute.iter_mut().find(|(known, name, _)| known == element && *name == attribute) {
            Some((.., count)) => {
                *count += 1;
                *count == 1
            }
            None => {
                self.by_attribute.push((element.clone(), attribute, 1));
                true
            }
        };
        if is_first && was_hidden && !self.before.contains(element) {
            self.before.push(element.clone());
        }
        match self.marked.iter_mut().find(|(known, _)| known == element) {
            Some((_, count)) => *count += 1,
            None => {
                self.marked.push((element.clone(), 1));
                let _ = element.set_attribute(MARKER, "");
            }
        }
        if !was_hidden {
            let _ = element.set_attribute(attribute, if attribute == "inert" { "" } else { "true" });
        }
    }

    fn show(&mut self, element: &Element, attribute: &'static str) {
        let hidden = self.by_attribute.iter().position(|(known, name, _)| known == element && *name == attribute);
        if let Some((at, (.., count))) = hidden.and_then(|at| Some((at, self.by_attribute.get_mut(at)?))) {
            *count -= 1;
            if *count == 0 {
                self.by_attribute.swap_remove(at);
                if !self.before.contains(element) {
                    let _ = element.remove_attribute(attribute);
                }
                self.before.retain(|known| known != element);
            }
        }
        let marked = self.marked.iter().position(|(known, _)| known == element);
        if let Some((at, (_, count))) = marked.and_then(|at| Some((at, self.marked.get_mut(at)?))) {
            *count -= 1;
            if *count == 0 {
                self.marked.swap_remove(at);
                let _ = element.remove_attribute(MARKER);
            }
        }
    }
}

/// Hides everything on the page from screen readers (and with `inert` from everybody) except `keep`
/// and what announces things, until what it answers is called.
pub(crate) fn mark_others(mut keep: Vec<Element>, inert: bool) -> impl FnOnce() + 'static {
    let attribute = if inert { "inert" } else { "aria-hidden" };
    let body = keep.first().and_then(|first| document_of(first).body());
    let mut hidden = Vec::new();
    if let Some(body) = &body {
        keep.extend(listed(body.query_selector_all("[aria-live],[role=\"status\"],output")));
        keep.retain(|element| body.contains(Some(element)));
        collect(body, &keep, &mut hidden);
    }
    HIDDEN.with_borrow_mut(|all| {
        all.locks += 1;
        hidden.iter().for_each(|element| all.hide(element, attribute));
    });
    move || {
        HIDDEN.with_borrow_mut(|all| {
            hidden.iter().for_each(|element| all.show(element, attribute));
            all.locks -= 1;
            if all.locks == 0 {
                *all = Hidden::default();
            }
        });
    }
}

fn collect(parent: &Element, keep: &[Element], hidden: &mut Vec<Element>) {
    if keep.contains(parent) {
        return;
    }
    let children = parent.children();
    for child in (0..children.length()).filter_map(|n| children.item(n)) {
        if child.local_name() == "script" {
            continue;
        } else if keep.iter().any(|element| child.contains(Some(element))) {
            collect(&child, keep, hidden);
        } else {
            hidden.push(child);
        }
    }
}
