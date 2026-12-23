// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/i18n/components/TranslationSafeMessage.tsx

//! What the source shows with `<Trans>`: text stands in an `<flx-i18n>` of its own.

use view::prelude::*;

/// `<Trans>"Create a server"</Trans>`, `<Trans>{tr!("Sign in to {name}", name)}</Trans>`.
/// `<Trans>` with elements inside is one of these around each piece of text.
#[component]
pub fn Trans(children: Node) -> Node {
    jsx! { <flx-i18n data-flx="i18n.translation-safe-message.wrap-text-segments.flx-i18n">{children}</flx-i18n> }
}
