// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/alt_text_tooltip/AltTextTooltip.tsx

use crate::emoji_tooltip::EmojiTooltipContent;
use css::AltTextTooltip as styles;
use ui_base::floating::Placement;
use ui_base::tooltip::{use_hover_floating_tooltip, HoverFloatingTooltipSurface, HoverFloatingTooltipTrigger};
use view::prelude::*;

#[component]
pub fn AltTextTooltip(alt_text: Str, on_popout_toggle: Option<Callback<bool>>, children: Node) -> Node {
    let tooltip = use_hover_floating_tooltip(200, Placement::TOP_END);
    let is_open = tooltip.is_open;
    use_effect((on_popout_toggle.clone(), is_open), move || {
        if let Some(toggle) = on_popout_toggle {
            toggle.call(is_open);
        }
    });
    jsx! { <>
        <HoverFloatingTooltipTrigger tooltip={tooltip.clone()}>{children}</HoverFloatingTooltipTrigger>
        <HoverFloatingTooltipSurface
            tooltip={tooltip}
            data-flx="ui.alt-text-tooltip.alt-text-tooltip.div.stop-propagation"
            onMouseDown={|e: MouseEvent| e.stop_propagation()}
            onClick={|e: MouseEvent| e.stop_propagation()}
        >
            <EmojiTooltipContent
                className={Str::from(styles::tooltip)}
                primaryContent={jsx! {
                    <span className={styles::text} data-flx="ui.alt-text-tooltip.alt-text-tooltip.text">{alt_text}</span>
                }}
                data-flx="ui.alt-text-tooltip.alt-text-tooltip.tooltip"
            />
        </HoverFloatingTooltipSurface>
    </> }
}
