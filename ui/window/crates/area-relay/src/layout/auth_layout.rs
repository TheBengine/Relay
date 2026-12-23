// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/{AuthLayout,AuthShell,NativeDragRegion}.tsx
// and auth/flow/AuthSurfaceTransition.tsx

use crate::auth::auth_layout_context::{AuthCardVariant, AuthLayoutContext, AUTH_LAYOUT_CONTEXT};
use crate::auth::{use_auth_shell_hint_capture, AuthBrandPanel, AuthCardContainer, LoginPage, RuntimeBoundary};
use css::{AuthLayout as styles, NativeDragRegion as drag_styles};
use ui_base::scroller::Scroller;
use view::prelude::*;

/// What a person sees who is not signed in: the sky, the card, and Relay's start screen in it.
#[component]
pub fn StartPage() -> Node {
    let variant = use_state(AuthCardVariant::default);
    let context = use_memo((), || AuthLayoutContext { set_card_variant: Some(Callback::new(move |to| variant.set(to))) });
    use_effect((), || {
        let page = dom::document().document_element().map(|page| page.class_list());
        page.iter().for_each(|classes| drop(classes.add_1("auth-page")));
        move || page.iter().for_each(|classes| drop(classes.remove_1("auth-page")))
    });
    let brand = host::instance::document().map(|document| {
        let name = document["app_public"]["branding"]["product_name"].as_str().unwrap_or("Relay").to_string();
        let host = dom::window().location().host().ok().filter(|host| !host.is_empty());
        jsx! { <AuthBrandPanel productName={name} host={host.map(Str::from)} /> }
    });
    use_auth_shell_hint_capture(brand.is_some());
    let main = style! { "opacity" => 1, "transform" => "translateY(0px) scale(1)" };
    AUTH_LAYOUT_CONTEXT.provide(context, jsx! { <>
        <div className={cx![styles::topDragRegion, drag_styles::nativeDragRegion]} data-flx="app.native-drag-region.native-drag-region-inner.native-drag-region" />
        <flx-app-auth-layout-scroller className={cx!["flx-element", styles::scrollerWrapper]} data-flx="app.auth-shell.scroller-wrapper--2">
            <Scroller className={styles::container} data-flx="app.auth-shell.container">
                <flx-app-auth-layout-backdrop className={cx!["flx-element", styles::characterBackground]} data-flx="app.auth-shell.character-background">
                    <flx-app-auth-layout-split className={cx!["flx-element", styles::leftSplit]} data-flx="app.auth-shell.left-split">
                        <flx-app-auth-layout-split-column className={cx!["flx-element", styles::leftSplitWrapper]} data-flx="app.auth-shell.left-split-wrapper">
                            <flx-app-auth-layout-main id="main-content" className={cx!["flx-element", styles::leftSplitAnimated]} tabIndex={-1} data-flx="app.auth-shell.main-content">
                                <flx-auth-surface-transition className={cx!["flx-element", styles::cardMotionWrap]} style={main} data-flx="auth.flow.auth-surface-transition.surface">
                                    <AuthCardContainer variant={variant.get()} className={styles::cardContainerInMotion} brandPanel={brand}>
                                        <RuntimeBoundary><LoginPage /></RuntimeBoundary>
                                    </AuthCardContainer>
                                </flx-auth-surface-transition>
                            </flx-app-auth-layout-main>
                        </flx-app-auth-layout-split-column>
                    </flx-app-auth-layout-split>
                </flx-app-auth-layout-backdrop>
            </Scroller>
        </flx-app-auth-layout-scroller>
    </> })
}
