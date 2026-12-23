// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useDocumentClassToggle.ts

use view::prelude::*;

pub fn use_document_class_toggle(class_name: &'static str, enabled: bool) {
    use_effect((class_name, enabled), move || {
        let classes = dom::document().document_element()?.class_list();
        let _ = classes.toggle_with_force(class_name, enabled);
        Some(move || {
            let _ = classes.remove_1(class_name);
        })
    });
}
