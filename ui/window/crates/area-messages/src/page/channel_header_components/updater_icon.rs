// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_header_components/UpdaterIcon.tsx, without Fluxer's desktop app

use base::tr;
use css::ChannelHeader as styles;
use icons::ArrowClockwiseIcon;
use state::{runtime_config, updater};
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

pub fn is_updater_icon_visible() -> bool {
    updater().has_update()
}

/// Shown when the server has a newer page. Relay updates itself, so `updater` never says so today.
#[component]
pub fn UpdaterIcon() -> Node {
    if !is_updater_icon_visible() {
        return Node::Empty;
    }
    let tooltip = tr!("Reload {name} to use web update", name = runtime_config().product_name());
    jsx! {
        <Tooltip text={tooltip.clone()} position={TooltipPosition::Bottom}>
            <FocusRing offset={-2}>
                <button type="button" className={styles::updateIconButton} aria-busy={false} aria-label={tooltip}
                    onClick={|| { let _ = dom::window().location().reload(); }}
                    data-flx="channel.channel-header-components.updater-icon.button.click">
                    <ArrowClockwiseIcon weight="bold" className={styles::updateIcon} data-flx="channel.channel-header-components.updater-icon.update-icon" />
                </button>
            </FocusRing>
        </Tooltip>
    }
}
