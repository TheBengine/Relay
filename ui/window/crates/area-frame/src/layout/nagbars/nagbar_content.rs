// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/NagbarContent.tsx

use css::NagbarContent as styles;
use view::prelude::*;

#[component]
pub fn NagbarContent(message: Node, actions: Node) -> Node {
    jsx! {
        <div className={styles::container} data-flx="app.nagbar-content.container">
            <p className={styles::message} dir="auto" data-flx="app.nagbar-content.message">{message}</p>
            {(!actions.is_empty()).then(|| jsx! {
                <div className={styles::actions} data-flx="app.nagbar-content.actions">{actions}</div>
            })}
        </div>
    }
}
