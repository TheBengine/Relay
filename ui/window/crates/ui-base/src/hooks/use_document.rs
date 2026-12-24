// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useDocumentClassToggle.ts, useInertBackground.ts, useIsRootDocumentFullscreen.ts and useHashParam.ts

use view::prelude::*;
use view::web::Event;

/// A class of `<html>` for as long as the component shows.
pub fn use_document_class_toggle(class_name: &'static str, enabled: bool) {
    use_effect((class_name, enabled), move || {
        let classes = dom::document().document_element().map(|root| root.class_list());
        if let Some(classes) = &classes {
            let _ = classes.toggle_with_force(class_name, enabled);
        }
        move || {
            if let Some(classes) = classes {
                let _ = classes.remove_1(class_name);
            }
        }
    });
}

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

pub fn read_hash_param(hash: &str, name: &str) -> Option<String> {
    hash.strip_prefix('#')?.strip_prefix(name)?.strip_prefix('=').map(str::to_owned)
}

/// `value` of an address that ends in `#name=value`.
pub fn use_hash_param(name: &'static str) -> Option<String> {
    let read = move || read_hash_param(&dom::window().location().hash().unwrap_or_default(), name);
    let value = use_state(read);
    use_effect(name, move || Listener::new(&dom::window(), "hashchange", move |_: Event| value.set(read())));
    value.get()
}

#[cfg(test)]
mod tests {
    use super::read_hash_param;

    #[test]
    fn reads_only_its_own() {
        assert_eq!(read_hash_param("#token=a=b", "token").as_deref(), Some("a=b"));
        assert_eq!(read_hash_param("#token=", "token").as_deref(), Some(""));
        assert_eq!(read_hash_param("#tokens=1", "token"), None);
        assert_eq!(read_hash_param("", "token"), None);
    }
}
