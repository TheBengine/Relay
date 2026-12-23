// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/resizable_pane/ResizablePaneHandles.tsx

use super::{ResizablePane, ResizeEdge};
use crate::floating::{Align, Placement, Side};
use crate::popover::use_popout_resize_placement;
use css::ResizablePaneHandles as styles;
use view::prelude::*;

/// In a popout only the edges that do not hang on its button.
fn edges_away_from_anchor(placement: Option<Placement>) -> Vec<ResizeEdge> {
    use ResizeEdge::*;
    let Some(Placement { side, align }) = placement else { return ResizeEdge::ALL.to_vec() };
    let away = match side {
        Side::Top => Top,
        Side::Bottom => Bottom,
        Side::Left => Left,
        Side::Right => Right,
    };
    let Some(align) = align else { return vec![away] };
    let (along, corner) = match (side, align) {
        (Side::Top, Align::Start) => (Right, TopRight),
        (Side::Top, Align::End) => (Left, TopLeft),
        (Side::Bottom, Align::Start) => (Right, BottomRight),
        (Side::Bottom, Align::End) => (Left, BottomLeft),
        (Side::Left, Align::Start) => (Bottom, BottomLeft),
        (Side::Left, Align::End) => (Top, TopLeft),
        (Side::Right, Align::Start) => (Bottom, BottomRight),
        (Side::Right, Align::End) => (Top, TopRight),
    };
    vec![away, along, corner]
}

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

/// `<ResizablePaneHandles pane={pane} label={|edge| ...} />` inside the element given to `use_resizable_pane`.
#[component]
pub fn ResizablePaneHandles(pane: ResizablePane, label: fn(ResizeEdge) -> Str) -> Node {
    let edges = edges_away_from_anchor(use_popout_resize_placement());
    jsx! {
        <>
            {edges.into_iter().map(|edge| jsx! {
                <button key={edge.as_str()} type="button" aria-label={label(edge)}
                    aria-keyshortcuts="ArrowLeft ArrowRight ArrowUp ArrowDown Home End Enter Backspace Delete"
                    className={cx![styles::handle, class_of(edge)]} data-resizable-pane-edge={edge.as_str()}
                    data-flx="ui.resizable-pane.resizable-pane-handles.handle.button" {..pane.handle_props(edge)} />
            }).collect::<Vec<_>>()}
        </>
    }
}
