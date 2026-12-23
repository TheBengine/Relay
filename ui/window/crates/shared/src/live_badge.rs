// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/LiveBadge.tsx

use base::tr;
use css::LiveBadge as styles;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

/// `on_voice_tile`: over a picture, where it needs its own ground.
#[component]
pub fn LiveBadge(
    class_name: Option<Str>,
    #[default(true)] show_tooltip: bool,
    #[default(TooltipPosition::Top)] tooltip_position: TooltipPosition,
    on_voice_tile: bool,
) -> Node {
    let badge = jsx! {
        <span className={cx![styles::liveBadge, on_voice_tile.then_some(styles::liveBadgeOnVoiceTile), class_name]}
            data-flx="ui.live-badge.live-badge">
            {tr!("Live")}
        </span>
    };
    if !show_tooltip {
        return badge;
    }
    jsx! { <Tooltip text={tr!("Screen sharing")} position={tooltip_position}>{badge}</Tooltip> }
}
