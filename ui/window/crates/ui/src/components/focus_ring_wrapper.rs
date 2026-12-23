// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/FocusRingWrapper.tsx

use crate::FocusRing;
use view::prelude::*;

/// Gives its only child a focus ring, and the attributes and handlers it was given itself:
/// where both have a handler, both run, the wrapper's first.
#[component]
pub fn FocusRingWrapper(
    children: Node,
    #[default(-2.0)] focus_ring_offset: f64,
    #[default(true)] focus_ring_enabled: bool,
    focus_ring_class_name: Option<Str>,
    focus_class_name: Option<Str>,
    focus_within_class_name: Option<Str>,
    class_name: Option<Str>,
    #[rest] rest: Attrs,
) -> Node {
    let child = children.only();
    let own = child.attrs();
    let mut more = own.clone().merge_both(rest);
    if class_name.as_ref().is_some_and(|name| !name.is_empty()) {
        more = more.set("class", cx![own.text("class"), class_name]);
    }
    jsx! {
        <FocusRing
            offset={focus_ring_offset}
            enabled={focus_ring_enabled}
            within={false}
            ringClassName={focus_ring_class_name}
            focusClassName={focus_class_name}
            focusWithinClassName={focus_within_class_name}
            data-flx="ui.focus-ring-wrapper.focus-ring"
        >
            {child.with_own_attrs(more)}
        </FocusRing>
    }
}
