// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/PasswordManagerAutocomplete.ts

use view::Attrs;

/// `PASSWORD_MANAGER_IGNORE_ATTRIBUTES`
pub fn password_manager_ignore_attributes() -> Attrs {
    let names = ["data-1p-ignore", "data-op-ignore", "data-lpignore", "data-bwignore", "data-protonpass-ignore"];
    let attrs = Attrs::new().set("autocomplete", "off").set("data-form-type", "other");
    names.into_iter().fold(attrs, |attrs, name| attrs.set(name, "true"))
}
