// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/slider/SliderTooltipPortal.tsx and useSliderTooltip.ts

use view::prelude::*;

/// The value above the thumb while it is held, hovered or moved with the keys.
#[component]
pub(super) fn SliderTooltipPortal(
    show_tooltip: bool,
    should_render: bool,
    value: f64,
    on_value_render: Option<Callback<f64, Node>>,
    thumb: Ref<Option<HtmlElement>>,
) -> Node {
    let _ = (show_tooltip, should_render, value, on_value_render, thumb);
    // TODO(tooltip, floating): waits for `ui_base`: the portal of the tooltips, `computePosition` with
    // offset 8, flip, shift 8 and arrow (placement top, fixed, once in a frame) and TOOLTIP_MOTION.
    Node::Empty
}
