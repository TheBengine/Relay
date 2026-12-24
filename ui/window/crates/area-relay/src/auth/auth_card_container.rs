// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/flow/AuthCardContainer.tsx

use super::auth_layout_context::AuthCardVariant;
use css::AuthLayout as styles;
use view::prelude::*;

#[component]
pub fn AuthCardContainer(variant: AuthCardVariant, class_name: Option<Str>, brand_panel: Node, children: Node) -> Node {
    let branded = !brand_panel.is_empty();
    jsx! {
        <flx-auth-card className={cx!["flx-element", styles::cardContainer, class_name]} data-flx="auth.flow.auth-card-container.div">
            <flx-auth-card-surface
                className={cx![
                    "flx-element", styles::card, (variant == AuthCardVariant::Standard, styles::cardStandard),
                    (branded, styles::cardBranded),
                ]}
                data-flx="auth.flow.auth-card-container.div--2"
            >
                {brand_panel}
                <flx-auth-card-form-side className={cx!["flx-element", styles::formSide]} data-flx="auth.flow.auth-card-container.div--4">
                    {children}
                </flx-auth-card-form-side>
            </flx-auth-card-surface>
        </flx-auth-card>
    }
}
