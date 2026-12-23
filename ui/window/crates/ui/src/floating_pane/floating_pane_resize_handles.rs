// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/floating_pane/FloatingPaneResizeHandles.tsx

use super::floating_pane_math::{Corner, ResizeEdge};
use crate::FocusRing;
use css::FloatingPaneResizeHandles as styles;
use ui_base::focus_ring::FOCUS_RING_CONTEXT;
use view::prelude::*;

fn class_of(edge: ResizeEdge) -> &'static str {
    match edge {
        ResizeEdge::Top => styles::edgeTop,
        ResizeEdge::Bottom => styles::edgeBottom,
        ResizeEdge::Left => styles::edgeLeft,
        ResizeEdge::Right => styles::edgeRight,
        ResizeEdge::TopLeft => styles::cornerTopLeft,
        ResizeEdge::TopRight => styles::cornerTopRight,
        ResizeEdge::BottomLeft => styles::cornerBottomLeft,
        ResizeEdge::BottomRight => styles::cornerBottomRight,
    }
}

/// The edges and corners to pull a floating pane by. One corner is a button with a mark, for keys too.
#[component]
pub fn FloatingPaneResizeHandles(
    on_resize_start: Callback<(ResizeEdge, PointerEvent)>,
    label: Str,
    grip_corner: Corner,
    on_grip_key_down: Callback<KeyboardEvent>,
    on_grip_double_click: Callback<MouseEvent>,
) -> Node {
    let grip = ResizeEdge::from(grip_corner);
    let ring_context = use_context(&FOCUS_RING_CONTEXT);
    let redraw = use_ref(|| None::<Frame>);
    // The corner moves with the size, and its focus ring with it.
    let grip_key_down = move |e: KeyboardEvent| {
        on_grip_key_down.call(e);
        redraw.set(Some(Frame::next(with!((ring_context) move |_| ring_context.invalidate()))));
    };
    let start = |edge: ResizeEdge| with!((on_resize_start) move |e: PointerEvent| on_resize_start.call((edge, e)));
    let handles = ResizeEdge::ALL.into_iter().filter(|edge| *edge != grip).map(|edge| jsx! {
        <div
            key={edge.as_str()}
            aria-hidden="true"
            className={cx![styles::handle, class_of(edge)]}
            onPointerDown={start(edge)}
            onDoubleClick={|e: MouseEvent| e.stop_propagation()}
            data-floating-pane-resize-edge={edge.as_str()}
            data-flx="ui.floating-pane.floating-pane-resize-handles.handle"
        />
    });
    jsx! { <>
        {handles.collect::<Vec<_>>()}
        <FocusRing offset={4.0} data-flx="ui.floating-pane.floating-pane-resize-handles.focus-ring">
            <button
                type="button"
                aria-label={label}
                className={cx![styles::handle, styles::grip, class_of(grip)]}
                onPointerDown={start(grip)}
                onKeyDown={grip_key_down}
                onDoubleClick={on_grip_double_click}
                data-floating-pane-resize-edge={grip.as_str()}
                data-flx="ui.floating-pane.floating-pane-resize-handles.grip"
            >
                <span className={styles::gripMark} data-flx="ui.floating-pane.floating-pane-resize-handles.grip-mark" />
            </button>
        </FocusRing>
    </> }
}
