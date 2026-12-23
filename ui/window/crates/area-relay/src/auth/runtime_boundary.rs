// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/flow/AuthRuntimeTargetBoundary.tsx, AuthShellLoadingState.tsx and AuthRouteLoadError.tsx

use base::tr;
use css::AuthPageStyles as styles;
use ui::{Button, Trans};
use view::prelude::*;

/// Shows the page once the core has said what it is (`host::instance`).
#[component]
pub fn RuntimeBoundary(children: Node) -> Node {
    let failed = use_state(|| false);
    let attempt = use_state(|| 0);
    let known = host::instance::document().is_some();
    use_effect(attempt.get(), move || {
        if known {
            return;
        }
        view::spawn(async move {
            if host::instance::resolve().await.is_err() {
                failed.set(true);
            }
        });
    });
    if known {
        return children;
    }
    if !failed.get() {
        return jsx! { <Loading /> };
    }
    let retry = move || {
        failed.set(false);
        attempt.update(|n| *n += 1);
    };
    jsx! {
        <div className={styles::errorContainer} data-flx="auth.flow.auth-route-load-error.container">
            <div className={styles::errorTitle} data-flx="auth.flow.auth-route-load-error.title"><Trans>"Could not load this page"</Trans></div>
            <div className={styles::errorText} data-flx="auth.flow.auth-route-load-error.text">
                <Trans>{tr!("Try again, or refresh {product} if the problem continues.", product = "Relay")}</Trans>
            </div>
            <div className={styles::disabledActions} data-flx="auth.flow.auth-route-load-error.actions">
                <Button onClick={retry} fitContainer data-flx="auth.flow.auth-route-load-error.retry"><Trans>"Try again"</Trans></Button>
            </div>
        </div>
    }
}

/// Grey bars where the page will be. The source remembers the height of last time; this has Relay's own.
#[component]
fn Loading() -> Node {
    let row = |index: usize| {
        let more = if index == 0 { "fluxer-boot-auth-primary" } else { "fluxer-boot-m" };
        jsx! {
            <div key={index} className={cx!["fluxer-boot-block fluxer-boot-rm", more]}
                style={style! { "width" => "100%", "height" => "2.25rem" }} data-flx="auth.flow.auth-shell-loading-state.row" />
        }
    };
    jsx! {
        <div className="fluxer-boot-auth-load" style={style! { "height" => "16.0625rem" }} aria-busy="true" data-mobile="0" data-flx="auth.flow.auth-shell-loading-state.card">
            <div className="fluxer-boot-auth-title" data-flx="auth.flow.auth-shell-loading-state.title">
                <div className="fluxer-boot-block fluxer-boot-rp fluxer-boot-s" style={style! { "width" => "8.5rem", "height" => "1.125rem" }}
                    data-flx="auth.flow.auth-shell-loading-state.title-block" />
            </div>
            <div className="fluxer-boot-auth-list" data-flx="auth.flow.auth-shell-loading-state.list">{(0..3).map(row).collect::<Vec<_>>()}</div>
        </div>
    }
}
