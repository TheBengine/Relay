// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/app/router/components/{RootComponent,AuthRootComponent}.tsx,
// features/navigation/hooks/useLastLocationPersistence.ts and features/ui/state/Location.ts

// Left out: phones, clicks on web push messages and the setup of a new Fluxer server.

use super::redirects::{current_search, login_path};
use super::routes;
use crate::hooks::use_loading_skeleton_retention::use_loading_skeleton_retention;
use crate::layout::app_skeleton::AppSkeleton;
use crate::layout::KeyboardModeListener;
use host::session::{session, State};
use router::replace_with;
use state::app::app_shell_presentation_policy::should_show_loading_skeleton;
use state::app::client_readiness::is_client_booting;
use state::{initialization, slots};
use ui_base::theme::use_holiday_classes;
use view::prelude::*;

rx::store!(pub fn last_location() -> Obs<Option<Str>> = Obs::new(None););

/// Once, when the storage can be read.
pub fn start() {
    host::storage::persist("Location").field("lastLocation", last_location()).start();
}

fn use_last_location_persistence(pathname: &str) {
    let account = session().account_key().filter(|_| session().state() == State::Authenticated);
    // `Accounts.isViewLive`: before the person is known, the page is only on its way to where they were.
    let account = account.filter(|_| state::users().is_current_user_hydrated());
    let pathname = Str::from(pathname.to_string());
    // `isViewLive`. Before that the last place has not been gone back to.
    let is_live = initialization().is_ready() || initialization().is_stale();
    use_effect((account.clone(), is_live, pathname.clone()), move || {
        if is_live && account.is_some() && (routes::is_channel_route(&pathname) || routes::is_special_page(&pathname)) {
            last_location().set(Some(pathname));
        }
    });
}

#[component]
pub fn RootComponent(children: Node) -> Node {
    use_holiday_classes();
    let pathname = router::use_location().pathname();
    let is_authenticated = session().is_authenticated();
    let is_switching = session().state() == State::Switching;
    let is_standalone = routes::is_standalone_path(&pathname);
    let has_restored_location = use_ref(|| false);
    let pending_redirect = use_ref(|| None::<String>);
    let is_loading =
        should_show_loading_skeleton(is_client_booting(), is_authenticated, session().is_initialized(), is_standalone);
    let dismisses_overlays = !is_authenticated || is_loading;
    use_layout_effect(dismisses_overlays, move || {
        if dismisses_overlays && slots::CLOSE_USER_PROFILES.is_filled() {
            slots::CLOSE_USER_PROFILES.call(());
        }
    });
    use_effect(
        (is_switching, is_authenticated, is_standalone),
        with!((pathname) move || {
            if is_switching || is_standalone {
                return;
            }
            if !is_authenticated {
                let here = pathname.clone() + &current_search();
                let target = pending_redirect.update(|target| target.get_or_insert(here).clone());
                replace_with(&login_path(&target));
            }
        }),
    );
    use_effect(
        (is_authenticated, pathname.clone()),
        with!((pathname) move || {
            let target = if is_authenticated { pending_redirect.replace(None) } else { None };
            if let Some(target) = target.filter(|target| *target != pathname + &current_search()) {
                replace_with(&target);
            }
        }),
    );
    let can_navigate = initialization().can_navigate_to_protected_routes();
    use_effect(
        (is_authenticated, can_navigate, pathname.clone()),
        with!((pathname) move || {
            let too_early = !is_authenticated || !can_navigate || pathname == routes::HOME || pathname == routes::APP;
            if too_early || has_restored_location.replace(true) {
                return;
            }
            let last = last_location().get_untracked().filter(|last| !last.is_empty() && **last != *pathname);
            if let Some(last) = last.filter(|_| pathname == routes::ME) {
                replace_with(&last);
            }
        }),
    );
    use_last_location_persistence(&pathname);
    let (is_retained, handle_transition_end) = use_loading_skeleton_retention(is_loading);
    let page = if is_loading { Node::Empty } else { jsx! { <><KeyboardModeListener />{children}</> } };
    jsx! {
        <>
            {page}
            {(is_loading || is_retained).then(|| jsx! {
                <AppSkeleton isExiting={!is_loading} onTransitionEnd={Callback::new(handle_transition_end)} />
            })}
        </>
    }
}

#[component]
pub fn AuthRootComponent(children: Node) -> Node {
    use_holiday_classes();
    let pathname = router::use_location().pathname();
    let is_authenticated = session().is_authenticated();
    let is_standalone = routes::is_standalone_path(&pathname);
    use_effect((is_authenticated, is_standalone, pathname.clone()), move || {
        if !is_authenticated && !is_standalone {
            replace_with(&login_path(&(pathname + &current_search())));
        }
    });
    jsx! { <><KeyboardModeListener />{children}</> }
}
