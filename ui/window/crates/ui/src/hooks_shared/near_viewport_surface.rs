// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useNearViewport.ts; the hook itself is in `shared::messaging`

use view::prelude::*;

/// What scrolls the messages; the list gives it, as pictures below its edge would else count as far away.
pub static NEAR_VIEWPORT_SURFACE: Context<Option<Callback<(), Option<web::Element>>>> = Context::new(|| None);

/// What scrolls, when the element stands in it.
pub fn resolve_observer_root(surface: Option<&Callback<(), Option<web::Element>>>, element: &web::Element) -> Option<web::Element> {
    surface?.call(()).filter(|root| root != element && root.contains(Some(element)))
}
