// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useInertBackground.ts

use view::prelude::*;

/// Nothing in the element can be clicked or get the focus while `inert`.
pub fn use_inert_background(container: impl Into<ElementRef>, inert: bool) {
    let container = container.into();
    use_effect((container.clone(), inert), move || {
        let node = container.get()?;
        let _ = node.toggle_attribute_with_force("inert", inert);
        Some(move || {
            let _ = node.remove_attribute("inert");
        })
    });
}
