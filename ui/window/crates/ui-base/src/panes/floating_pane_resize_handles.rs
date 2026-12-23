// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/floating_pane/FloatingPaneResizeHandles.tsx

use super::{Corner, ResizeEdge};
use crate::focus_ring::{FocusRing, FOCUS_RING_CONTEXT};
use crate::utils::later::next_frame;
use css::FloatingPaneResizeHandles as styles;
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

/// Handles at all edges of a floating pane, one of them with the keyboard.
/// `on_resize_start` is called when a pointer goes down on one.
#[component]
pub fn FloatingPaneResizeHandles(
    on_resize_start: Callback<(ResizeEdge, PointerEvent)>,
    label: Str,
    grip_corner: Corner,
    on_grip_key_down: Callback<KeyboardEvent>,
    on_grip_double_click: Callback<MouseEvent>,
) -> Node {
    let ring_context = use_context(&FOCUS_RING_CONTEXT);
    let start = |edge| with!((on_resize_start) move |e: PointerEvent| on_resize_start.call((edge, e)));
    let grip = grip_corner.edge();
    let on_key_down = move |e: KeyboardEvent| {
        on_grip_key_down.call(e);
        let ring_context = ring_context.clone();
        next_frame(move || ring_context.invalidate());
    };
    let edges = ResizeEdge::ALL.into_iter().filter(|edge| *edge != grip);
    jsx! {
        <>
            {edges.map(|edge| jsx! {
                <div key={edge.as_str()} aria-hidden={true} className={cx![styles::handle, class_of(edge)]}
                    onPointerDown={start(edge)} onDoubleClick={|e: MouseEvent| e.stop_propagation()}
                    data-floating-pane-resize-edge={edge.as_str()}
                    data-flx="ui.floating-pane.floating-pane-resize-handles.handle" />
            }).collect::<Vec<_>>()}
            <FocusRing offset={4} data-flx="ui.floating-pane.floating-pane-resize-handles.focus-ring">
                <button type="button" aria-label={label}
                    className={cx![styles::handle, styles::grip, class_of(grip)]}
                    onPointerDown={start(grip)} onKeyDown={on_key_down} onDoubleClick={on_grip_double_click}
                    data-floating-pane-resize-edge={grip.as_str()}
                    data-flx="ui.floating-pane.floating-pane-resize-handles.grip">
                    <span className={styles::gripMark}
                        data-flx="ui.floating-pane.floating-pane-resize-handles.grip-mark" />
                </button>
            </FocusRing>
        </>
    }
}
