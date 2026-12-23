// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/OutlineFrame.tsx

// `hideTopBorder` is `sides` with `top: false`.

use super::frame_context::{FrameSides, FRAME_CONTEXT};
use super::sidebar_resize_handle::SidebarResizeHandle;
use css::OutlineFrame as styles;
use view::prelude::*;

#[component]
pub fn OutlineFrame(
    sidebar_divider: bool,
    sidebar_resize_handle: bool,
    corner_cap: bool,
    sides: Option<FrameSides>,
    nagbar: Node,
    children: Node,
    class_name: Option<Str>,
) -> Node {
    let sides = sides.unwrap_or_default();
    let none = |shown: bool| (!shown).then_some("none");
    let frame_style = style! {
        "--outline-frame-clip-radius" => (!sides.left).then_some("var(--outline-radius, 0px)"),
        "--outline-frame-start-border-width" => (!sides.left).then_some("0px"),
        "border-left" => none(sides.left),
        "border-right" => none(sides.right),
        "border-bottom" => none(sides.bottom),
    };
    jsx! {
        <div className={styles::bounds} data-flx="app.outline-frame.bounds">
            <div className={cx![
                    styles::frame,
                    (sides.top, styles::frameShowTop),
                    (!sides.top, styles::frameHideTop),
                    (corner_cap, styles::frameCornerCap),
                    class_name,
                ]}
                style={frame_style} data-flx="app.outline-frame.frame">
                {FRAME_CONTEXT.provide(Some(sides), jsx! {
                    <>
                        <div className={styles::clip} data-flx="app.outline-frame.clip">
                            {nagbar}
                            <div className={styles::contentWrapper} data-flx="app.outline-frame.content-wrapper">
                                {sidebar_divider.then(|| jsx! { <div className={styles::divider} aria-hidden="true" data-flx="app.outline-frame.divider" /> })}
                                {sidebar_resize_handle.then(|| jsx! { <SidebarResizeHandle /> })}
                                <div className={styles::body} data-flx="app.outline-frame.body">{children}</div>
                            </div>
                        </div>
                        {corner_cap.then(|| jsx! { <div className={styles::cornerCap} aria-hidden="true" data-flx="app.outline-frame.corner-cap" /> })}
                    </>
                })}
            </div>
        </div>
    }
}
