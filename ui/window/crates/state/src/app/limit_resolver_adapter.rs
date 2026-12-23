// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/utils/LimitResolverAdapter.ts, LimitContext.ts and packages/limits/src

use base::Str;

/// Whose limit is asked for.
#[derive(Clone, Debug, Default)]
pub struct LimitContext {
    pub traits: Vec<Str>,
    pub guild_features: Vec<Str>,
}

pub fn resolve_limit(_key: &'static str, fallback: f64, _context: &LimitContext) -> f64 {
    fallback
}

/// The same with `evaluationContext: 'guild'`.
pub fn resolve_guild_limit(_key: &'static str, fallback: f64, _context: &LimitContext) -> f64 {
    fallback
}

/// `DEFAULT_STOCK_LIMITS`
pub fn stock_limit(_key: &'static str) -> f64 {
    0.0
}
