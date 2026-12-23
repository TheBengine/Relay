// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/resizable_pane/ResizablePaneHandles.tsx

use crate::floating_pane::ResizeEdge;
use css::ResizablePaneHandles as styles;
use ui_base::floating::{Align, Placement, Side};
use view::prelude::*;

const KEY_SHORTCUTS: &str = "ArrowLeft ArrowRight ArrowUp ArrowDown Home End Enter Backspace Delete";

/// A popout grows away from the button it hangs on.
fn edges_away_from_anchor(placement: Placement) -> Vec<ResizeEdge> {
    let side = match placement.side {
        Side::Top => ResizeEdge::Top,
        Side::Bottom => ResizeEdge::Bottom,
        Side::Left => ResizeEdge::Left,
        Side::Right => ResizeEdge::Right,
    };
    let Some(align) = placement.align else { return vec![side] };
    let along = match (placement.side, align) {
        (Side::Top | Side::Bottom, Align::Start) => ResizeEdge::Right,
        (Side::Top | Side::Bottom, Align::End) => ResizeEdge::Left,
        (Side::Left | Side::Right, Align::Start) => ResizeEdge::Bottom,
        (Side::Left | Side::Right, Align::End) => ResizeEdge::Top,
    };
    let corner = match (side, along) {
        (ResizeEdge::Top, ResizeEdge::Left) | (ResizeEdge::Left, ResizeEdge::Top) => ResizeEdge::TopLeft,
        (ResizeEdge::Top, _) | (ResizeEdge::Right, ResizeEdge::Top) => ResizeEdge::TopRight,
        (ResizeEdge::Bottom, ResizeEdge::Left) | (ResizeEdge::Left, _) => ResizeEdge::BottomLeft,
        _ => ResizeEdge::BottomRight,
    };
    vec![side, along, corner]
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

/// The edges and corners to pull a pane by. `get_handle_props` is that of `use_resizable_pane`.
#[component]
pub fn ResizablePaneHandles(
    get_handle_props: Callback<ResizeEdge, Attrs>,
    labels: Callback<ResizeEdge, Str>,
    /// Where the popout around it stands.
    // TODO: the source reads it with `usePopoutResizePlacement` (features/ui/popover), which is not there yet.
    placement: Option<Placement>,
) -> Node {
    let edges = placement.map_or_else(|| ResizeEdge::ALL.to_vec(), edges_away_from_anchor);
    let handles = edges.into_iter().map(|edge| jsx! {
        <button
            key={edge.as_str()}
            type="button"
            aria-label={labels.call(edge)}
            aria-keyshortcuts={KEY_SHORTCUTS}
            className={cx![styles::handle, class_of(edge)]}
            data-resizable-pane-edge={edge.as_str()}
            data-flx="ui.resizable-pane.resizable-pane-handles.handle.button"
            {..get_handle_props.call(edge)}
        />
    });
    jsx! { <>{handles.collect::<Vec<_>>()}</> }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges() {
        let of = |placement: Placement| edges_away_from_anchor(placement).iter().map(|edge| edge.as_str()).collect::<Vec<_>>().join(" ");
        let all: Vec<_> = Placement::ALL.iter().map(|placement| format!("{}: {}", placement.as_str(), of(*placement))).collect();
        for expected in [
            "top: top", "bottom: bottom", "left: left", "right: right",
            "top-start: top right top-right", "top-end: top left top-left",
            "bottom-start: bottom right bottom-right", "bottom-end: bottom left bottom-left",
            "left-start: left bottom bottom-left", "left-end: left top top-left",
            "right-start: right bottom bottom-right", "right-end: right top top-right",
        ] {
            assert!(all.iter().any(|one| one == expected), "{expected}");
        }
    }
}
