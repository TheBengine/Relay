// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/AppShellPresentationPolicy.ts

/// The bar at the bottom belongs to the mobile layout and is left out.
pub fn should_show_loading_skeleton(
    booting: bool,
    is_authenticated: bool,
    is_auth_session_initialized: bool,
    should_bypass_gateway: bool,
) -> bool {
    !should_bypass_gateway && is_authenticated && (!is_auth_session_initialized || booting)
}
