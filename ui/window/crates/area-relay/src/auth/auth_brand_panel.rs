// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/components/AuthBrandPanel.tsx and ui/components/icons/FluxerWordmark.tsx

use base::tr;
use css::AuthBrandPanel as styles;
use view::prelude::*;

/// Relay's core gives no logo, wordmark or background, so the name stands there as text.
#[component]
pub fn AuthBrandPanel(product_name: Str, host: Option<Str>) -> Node {
    let label = tr!("{product} wordmark", product = &product_name);
    let style = style! { "align-items" => "center", "display" => "block", "font-weight" => 800, "line-height" => 1.1 };
    jsx! {
        <flx-auth-card-brand className={cx!["flx-element", styles::brand, styles::card, styles::textTier]} data-flx="auth.components.auth-brand-panel.brand">
            <flx-auth-card-brand-identity className={cx!["flx-element", styles::identity]} data-flx="auth.components.auth-brand-panel.identity">
                <span className={styles::wordmark} style={style} role="img" dir="auto" aria-label={label} data-flx="auth.components.auth-brand-panel.wordmark">
                    {product_name}
                </span>
            </flx-auth-card-brand-identity>
            {host.map(|host| jsx! {
                <span className={styles::host} dir="ltr" data-flx="auth.components.auth-brand-panel.host">{host}</span>
            })}
        </flx-auth-card-brand>
    }
}
