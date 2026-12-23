// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildsLayout.tsx (`GuildsLayout`, without the panes of phones)

use super::GuildList;
use crate::awaiting::user_area::current_user;
use crate::layout::nagbars::app_layout_hooks::use_active_nagbars;
use crate::layout::nagbars::top_nagbar_context::TOP_NAGBAR_CONTEXT;
use crate::layout::{NagbarContainer, OutlineFrame, UserArea};
use css::GuildsLayout as styles;
use state::slots;
use ui_base::state::sidebar_width::sidebar_width;
use view::prelude::*;

const OVERLAY_HEIGHT: &str = "--layout-user-area-overlay-height";

/// The lists end above the user area, however high it is.
fn use_user_area_overlay_height(layout: Ref<Option<HtmlElement>>, area: Ref<Option<HtmlElement>>, reserved: bool) {
    use_effect(reserved, move || {
        let layout = layout.get()?;
        let area = area.get().filter(|_| reserved)?;
        let shown = std::cell::Cell::new(0.0);
        let apply = move |height: f64| {
            let height = height.ceil();
            if height == shown.replace(height) {
                return;
            }
            let _ = match height > 0.0 {
                true => layout.style().set_property(OVERLAY_HEIGHT, &format!("{height}px")),
                false => layout.style().remove_property(OVERLAY_HEIGHT).map(drop),
            };
        };
        apply(area.get_bounding_client_rect().height());
        let measured = area.clone();
        Some(ResizeWatch::new(&[&area], move |_| apply(measured.get_bounding_client_rect().height())))
    });
}

/// The rail at the left, the user area below it, and beside them the frame with the page.
#[component]
pub fn GuildsLayout(children: Node) -> Node {
    let user = current_user();
    let fullscreen = slots::CALL_FULLSCREEN.is_filled() && slots::CALL_FULLSCREEN.call(());
    let reserves_space = user.is_some() && !fullscreen;
    let layout_ref = use_ref(|| None::<HtmlElement>);
    let user_area_ref = use_ref(|| None::<HtmlElement>);
    use_user_area_overlay_height(layout_ref, user_area_ref, reserves_space);
    let nagbars = use_active_nagbars();
    let relay_rows = if slots::RELAY_CONNECTION_ROWS.is_filled() { slots::RELAY_CONNECTION_ROWS.call(()) } else { 0 };
    let rows = nagbars.len() + relay_rows;
    let stack = (!fullscreen && rows > 0).then(|| {
        jsx! {
            <div className={styles::nagbarStack} data-flx="app.guilds-layout.nagbar-stack">
                <NagbarContainer nagbars={nagbars} />
                {(relay_rows > 0).then(|| slots::RELAY_CONNECTION_BAR.call(()))}
            </div>
        }
    });
    let frame = jsx! {
        <OutlineFrame className={cx![styles::outlineFrame, (fullscreen, styles::outlineFrameFullscreen)]}
            cornerCap={!fullscreen} sidebarDivider={!fullscreen} sidebarResizeHandle={!fullscreen}
            nagbar={stack.unwrap_or_default()}>
            <div id="main-content" className={cx![styles::contentInner, (fullscreen, styles::contentInnerFullscreen)]}
                tabIndex={-1} data-flx="app.guilds-layout.main-content">
                {children}
            </div>
        </OutlineFrame>
    };
    jsx! {
        <div ref={layout_ref} className={cx![
                styles::guildsLayoutContainer,
                (fullscreen, styles::guildsLayoutFullscreen),
                (reserves_space, styles::guildsLayoutReserveSpace),
            ]}
            style={style! { "--layout-sidebar-width" => sidebar_width().css_value().filter(|width| !width.is_empty()) }}
            data-flx="app.guilds-layout.guilds-layout">
            {(!fullscreen).then(|| jsx! { <GuildList key="guild-list" inert={false} /> })}
            <div key="content" className={cx![styles::contentContainer, (fullscreen, styles::contentContainerFullscreen)]}
                data-flx="app.guilds-layout.content-container">
                {TOP_NAGBAR_CONTEXT.provide(rows, frame)}
            </div>
            {user.filter(|_| !fullscreen).map(|user| jsx! {
                <div ref={user_area_ref} className={styles::userAreaWrapper} data-flx="app.guilds-layout.user-area-wrapper">
                    <UserArea user={user} />
                </div>
            })}
        </div>
    }
}
