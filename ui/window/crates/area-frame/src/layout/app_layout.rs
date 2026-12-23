// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/AppLayout.tsx, without the managers of voice,
// devices and the recovery kit, which draw nothing here and belong to other areas

use crate::window::app_notification_badge::AppBadge;
use css::AppLayout as styles;
use view::prelude::*;

fn is_standalone() -> bool {
    dom::window().match_media("(display-mode: standalone)").ok().flatten().is_some_and(|query| query.matches())
}

#[component]
pub fn AppLayout(children: Node) -> Node {
    let standalone = use_memo((), is_standalone);
    jsx! {
        <>
            <AppBadge />
            <div className={cx![styles::appLayout, (standalone, styles::appLayoutStandalone)]} data-flx="app.app-layout.app-layout">
                {children}
            </div>
        </>
    }
}
