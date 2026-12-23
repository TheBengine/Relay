// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/scroller/ScrollerTrack.tsx

use super::{ScrollAxis, Scrollbar};
use crate::hooks::use_pressable::is_touch_device;
use css::ScrollerTrack as styles;
use view::prelude::*;

#[component]
pub fn ScrollerTrack(
    orientation: ScrollAxis,
    scrollbar: Scrollbar,
    has_track: bool,
    is_visible: bool,
    animate_visibility: bool,
    is_dragging: bool,
    track_ref: Callback<Option<web::Element>>,
    thumb_ref: Callback<Option<web::Element>>,
    on_track_pointer_down: Callback<PointerEvent>,
    on_thumb_pointer_down: Callback<PointerEvent>,
    on_wheel: Option<Callback<WheelEvent>>,
) -> Node {
    if !has_track {
        return Node::Empty;
    }
    let track_class_name = cx![
        styles::track,
        (orientation.is_vertical(), styles::vertical),
        (!orientation.is_vertical(), styles::horizontal),
        (scrollbar == Scrollbar::Regular, styles::regular),
        (is_visible, styles::visible),
    ];
    let pointer_events = if !is_touch_device() && is_visible { "auto" } else { "none" };
    jsx! {
        <div
            ref={track_ref}
            className={track_class_name}
            onPointerDown={on_track_pointer_down}
            onWheel={on_wheel}
            style={style! { "pointer-events" => pointer_events, "transition" => (!animate_visibility).then_some("none") }}
            role="presentation"
            data-sheet-drag-disabled="true"
            data-flx="ui.scroller.scroller-track.presentation.track-pointer-down"
        >
            <div
                ref={thumb_ref}
                className={cx![styles::thumb, (is_dragging, styles::active)]}
                onPointerDown={on_thumb_pointer_down}
                data-scroller-thumb="true"
                data-sheet-drag-disabled="true"
                role="presentation"
                data-flx="ui.scroller.scroller-track.presentation.thumb-pointer-down"
            />
        </div>
    }
}
