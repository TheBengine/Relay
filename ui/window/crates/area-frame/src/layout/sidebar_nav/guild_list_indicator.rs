// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildListIndicator.ts

use ui_base::motion::Target;
use ui_base::theme::rem_from_px;

/// How tall the bar beside a row stands.
pub fn resolve_guild_list_indicator_bar_target(is_selected: bool, show_hover_state: bool) -> Target {
    let height = match (is_selected, show_hover_state) {
        (true, _) => 40,
        (false, true) => 20,
        (false, false) => 8,
    };
    ui_base::target! { "opacity" => 1, "height" => rem_from_px(height) }
}
