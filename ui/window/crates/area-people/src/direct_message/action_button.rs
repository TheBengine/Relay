// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/friends/ActionButton.tsx

use css::ActionButton as styles;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

#[component]
pub fn ActionButton(tooltip: Str, on_click: Callback<MouseEvent>, class_name: Option<Str>, children: Node) -> Node {
    jsx! {
        <Tooltip text={tooltip} position={TooltipPosition::Top}>
            <FocusRing>
                <button
                    type="button"
                    className={cx![styles::button, class_name]}
                    onClick={move |event: MouseEvent| {
                        event.stop_propagation();
                        on_click.call(event);
                    }}
                    data-flx="channel.friends.action-button.button.stop-propagation"
                >
                    {children}
                </button>
            </FocusRing>
        </Tooltip>
    }
}
