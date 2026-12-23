// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/PasswordManagerAutocomplete.ts

use view::Attrs;

/// `PASSWORD_MANAGER_IGNORE_ATTRIBUTES`
pub fn password_manager_ignore_attributes() -> Attrs {
    Attrs::new()
        .set("autocomplete", "off")
        .set("data-1p-ignore", "true")
        .set("data-op-ignore", "true")
        .set("data-lpignore", "true")
        .set("data-bwignore", "true")
        .set("data-form-type", "other")
        .set("data-protonpass-ignore", "true")
}

pub fn should_apply_password_manager_ignore_attributes(r#type: Option<&str>, auto_complete: Option<&str>) -> bool {
    if matches!(r#type.unwrap_or("text").to_lowercase().as_str(), "email" | "password") {
        return false;
    }
    matches!(auto_complete.unwrap_or_default().trim().to_lowercase().as_str(), "" | "off")
}
