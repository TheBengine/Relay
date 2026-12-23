// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/state/AuthLayoutContext.ts and flow/useAuthPresentation.ts

use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AuthCardVariant {
    #[default]
    Default,
    Standard,
}

#[derive(Clone, PartialEq, Default)]
pub struct AuthLayoutContext {
    pub set_card_variant: Option<Callback<AuthCardVariant>>,
}

pub static AUTH_LAYOUT_CONTEXT: Context<AuthLayoutContext> = Context::new(AuthLayoutContext::default);

/// The page inside says how wide its card is.
pub fn use_auth_presentation(variant: AuthCardVariant) {
    let context = use_context(&AUTH_LAYOUT_CONTEXT);
    use_layout_effect(variant, move || {
        if let Some(set) = context.set_card_variant {
            set.call(variant);
        }
    });
}
