// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MemberListContainer.tsx

use base::{texts, tr, Id};
use css::MemberListContainer as styles;
use ui_base::hooks::{use_roving_focus_list, RovingFocus};
use ui_base::scroller::{Scroller, ScrollerHandle};
use ui_base::state::keyboard_mode;
use view::prelude::*;

#[component]
pub fn MemberListContainer(
    channel_id: Id,
    identity_key: Option<Str>,
    children: Node,
    class_name: Option<Str>,
    handle: Option<ScrollerHandle>,
    estimated_content_size: Option<f64>,
    on_scroll: Option<Callback>,
    on_resize: Option<Callback>,
) -> Node {
    let navigation_ref = use_roving_focus_list(RovingFocus {
        focusable_selector: r#"[data-member-list-focus-item="true"]"#.into(),
        enabled: keyboard_mode().enabled(),
        restore_focus_on_window_focus: false,
    });
    let identity = identity_key.unwrap_or_else(|| channel_id.to_string().into());
    jsx! {
        <aside
            ref={navigation_ref}
            className={cx![styles::memberListContainer, class_name]}
            aria-label={tr!(texts::MEMBERS)}
            data-flx="channel.member-list-container.member-list-container"
        >
            <Scroller
                handle={handle}
                className={styles::memberListScroller}
                key={format!("member-list-scroller-{identity}")}
                onScroll={on_scroll.map(|told| Callback::new(move |_| told.run()))}
                onResize={on_resize.map(|told| Callback::new(move |_| told.run()))}
                estimatedContentSize={estimated_content_size}
                data-flx="channel.member-list-container.member-list-scroller"
            >
                {children}
            </Scroller>
        </aside>
    }
}
