// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/app/App.tsx and app/AuthRoot.tsx

use super::use_window_event_listeners;
use crate::hooks::use_inert_background::use_inert_background;
use crate::layout::{AppSkipLinks, GlobalOverlays, SkipToContentLink};
use crate::router::pages;
use css::App as styles;
use icons::{IconStyle, Weight, ICON_STYLE};
use router::{use_router, Outlet, RouterProvider};
use shared::theme_settings::applied_css;
use state::app::instance_brand_style::get_instance_brand_style;
use state::slots;
use ui::commands::modal_commands::has_modal_open;
use ui::components::SVGMasks;
use ui_base::accessibility::ScreenReaderAnnouncer;
use ui_base::dnd::DndContext;
use ui_base::focus_ring::FocusRingScope;
use ui_base::overlay::portal_host::{active_portal_host, set_active_portal_host};
use ui_base::state::popouts;
use ui_base::theme::*;
use view::prelude::*;

const QUICK_SWITCHER_PORTAL_ID: &str = "quick_switcher-modal-root";

/// A window of its own that was used before no longer takes the dialogs.
fn use_foreign_portal_host_clearing() {
    use_effect((), || {
        let clear = |_: web::Event| {
            let document = dom::document();
            if active_portal_host().is_some_and(|host| host.owner_document().as_ref() != Some(&document)) {
                set_active_portal_host(None);
            }
        };
        let on = |name| Listener::with(&dom::document(), name, Listen::CAPTURE, clear);
        vec![on("pointerdown"), on("focusin"), on("keydown")]
    });
}

/// `useKeybindManager`
fn use_keybind_manager() {
    use_effect((), || {
        let manager = state::keybindings::keybind_manager::keybind_manager();
        manager.init();
        move || manager.destroy()
    });
}

/// Everything on `<html>` and in the head that the settings and the server decide.
fn use_look(is_auth_layout: bool) {
    let brand = get_instance_brand_style();
    let compact = state::user_settings().get_message_display_compact();
    use_page_classes();
    use_window_event_listeners();
    use_rem_scale_tracking();
    use_theme_css_variables(ThemeCssVariables::of_settings(is_auth_layout, compact, brand.theme_color));
    use_instance_custom_css(brand.custom_css, None);
    let own_css = applied_css();
    let applied = !own_css.custom_css_off();
    use_custom_theme_style(CustomThemeStyle {
        enabled_theme_css: applied.then(|| theme_profile().active_theme_css()),
        custom_theme_css: if applied { theme_profile().custom_theme_css() } else { None },
        assets: theme_library().assets(),
        revision: theme_library().revision(),
        media_endpoint: state::runtime_config().media_endpoint(),
        // Only the desktop program lets the user trust sites.
        trusted_sites: Vec::new(),
        on_missing_references: Callback::new(|references| own_css.set_missing_references(references)),
        on_blocked_url: Callback::new(|url| own_css.record_blocked_url(url)),
        on_css_rejected: Callback::new(|rejected| own_css.set_css_rejected(rejected)),
    });
}

/// `isAuthLayout`: sign-in pages are dark and have no lists to skip to.
fn use_is_auth_layout() -> bool {
    use_router().state().matches.iter().any(|found| found.route.id == pages::AUTH_LAYOUT)
}

/// An owner that is not there yet is not asked.
fn shown(slot: &slots::Slot<(), Node>) -> Node {
    if slot.is_filled() { slot.call(()) } else { Node::Empty }
}

#[component]
fn AppWrapper(children: Node) -> Node {
    let is_auth_layout = use_is_auth_layout();
    let container_ref = use_ref(|| None::<HtmlElement>);
    use_inert_background(container_ref, has_modal_open() || popouts().requires_backdrop(&dom::document()));
    use_foreign_portal_host_clearing();
    use_keybind_manager();
    use_look(is_auth_layout);
    let session = host::gateway::connection().session_id.get();
    use_effect(session.clone(), move || state::member_sidebar().synchronize_gateway_session(session));
    jsx! {
        <>
            <SVGMasks />
            <div ref={container_ref} className={styles::appContainer} data-flx="app.app.app-wrapper.app-container">
                <FocusRingScope containerRef={container_ref}>
                    {if is_auth_layout { jsx! { <SkipToContentLink /> } } else { jsx! { <AppSkipLinks /> } }}
                    {children}
                </FocusRingScope>
            </div>
            <div className={styles::overlayScope} data-flx="app.app.app-wrapper.overlay-scope">
                {shown(&slots::NEKO)}
                <ScreenReaderAnnouncer />
                <div id={QUICK_SWITCHER_PORTAL_ID} className={styles::quickSwitcherPortal} data-overlay-pass-through="true"
                    aria-hidden="true" data-flx="app.app.app-wrapper.quick-switcher-portal" />
                <GlobalOverlays />
                {shown(&slots::CALL_OVERLAYS)}
                {(!is_auth_layout).then(|| shown(&slots::QUICK_CSS_EDITOR))}
            </div>
        </>
    }
}

/// While nobody is signed in when the window opens.
#[component]
fn AuthWrapper(children: Node) -> Node {
    let container_ref = use_ref(|| None::<HtmlElement>);
    use_inert_background(container_ref, has_modal_open());
    use_look(true);
    jsx! {
        <>
            <div ref={container_ref} className={styles::appContainer} data-flx="app.auth-root.auth-wrapper.app-container">
                <FocusRingScope containerRef={container_ref}>
                    <SkipToContentLink />
                    {children}
                </FocusRingScope>
            </div>
            <div className={styles::overlayScope} data-flx="app.auth-root.auth-wrapper.overlay-scope">
                <ScreenReaderAnnouncer />
                <GlobalOverlays />
            </div>
        </>
    }
}

#[component]
fn AppPages() -> Node {
    let router = use_memo((), || {
        let router = pages::app_router();
        rx::untracked(|| state::navigation().initialize(router.clone()));
        router
    });
    jsx! { <DndContext><RouterProvider router={router}><AppWrapper><Outlet /></AppWrapper></RouterProvider></DndContext> }
}

#[component]
fn AuthPages() -> Node {
    let router = use_memo((), || {
        let router = pages::auth_router();
        rx::untracked(|| state::navigation().initialize(router.clone()));
        router
    });
    jsx! { <RouterProvider router={router}><AuthWrapper><Outlet /></AuthWrapper></RouterProvider> }
}

/// The whole window. Once somebody has signed in it keeps the pages of the app, also after signing out.
#[component]
pub fn App() -> Node {
    let was_signed_in = use_ref(|| false);
    let signed_in = host::session::session().is_authenticated() || was_signed_in.get();
    was_signed_in.set(signed_in);
    let style = IconStyle { color: "currentColor".into(), weight: Weight::Fill, size: None };
    ICON_STYLE.provide(style, if signed_in { jsx! { <AppPages key="app" /> } } else { jsx! { <AuthPages key="auth" /> } })
}
