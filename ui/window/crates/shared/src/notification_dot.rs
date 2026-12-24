// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/NotificationDot.tsx

use view::prelude::*;

#[component]
pub fn NotificationDot(class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    jsx! { <span className={cx![css::NotificationDot::dot, class_name]} aria-hidden="true" data-flx="ui.notification-dot.dot" {..rest} /> }
}
