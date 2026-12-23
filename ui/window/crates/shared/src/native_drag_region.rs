// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/NativeDragRegion.tsx

use view::prelude::*;

/// The window is moved by what is empty in it. Its `data-flx` always wins.
#[component]
pub fn NativeDragRegion(children: Node, class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    jsx! {
        <div {..rest} className={cx![class_name, css::NativeDragRegion::nativeDragRegion]}
            data-flx="app.native-drag-region.native-drag-region-inner.native-drag-region">
            {children}
        </div>
    }
}
