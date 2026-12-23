// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/skeleton/AppSkeleton.tsx

//! The grey window while it connects. The source draws it twice: a script in the page before the window is loaded, and
//! these components after. Here the script draws both (`scripts/page.py`), so that the one passes into the other unseen.

use css::AppSkeleton as styles;
use view::prelude::*;

fn drawn_by_the_page() -> Str {
    let draw = js_sys::Reflect::get(&dom::window(), &"__FLUXER_BOOT_SHELL__".into()).ok();
    let drawn = draw.and_then(|draw| draw.dyn_into::<js_sys::Function>().ok()?.call0(&JsValue::NULL).ok()?.as_string());
    drawn.unwrap_or_default().into()
}

#[component]
pub fn AppSkeleton(is_exiting: bool, on_transition_end: Callback<TransitionEvent>) -> Node {
    let drawn = use_memo((), drawn_by_the_page);
    let end = move |event: TransitionEvent| on_transition_end.call(event);
    jsx! {
        <flx-app-skeleton className={cx![styles::container, (is_exiting, styles::containerExiting)]}
            aria-busy={(!is_exiting).then_some("true")} aria-hidden={is_exiting.then_some("true")}
            onTransitionEnd={end} dangerouslySetInnerHTML={drawn} data-flx="app.skeleton.app-skeleton.container--2" />
    }
}
