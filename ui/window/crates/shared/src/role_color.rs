// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/PermissionComponents.tsx

use base::Str;

pub const DEFAULT_ROLE_COLOR_HEX: &str = "#99aab5";

pub fn get_role_color(color: u32) -> Str {
    format!("#{color:06x}").into()
}

/// The colour of the dot before a role; one without a colour is grey.
pub fn get_role_swatch_color(color: u32) -> Str {
    if color == 0 { DEFAULT_ROLE_COLOR_HEX.into() } else { get_role_color(color) }
}
