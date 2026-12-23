// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/shared/PickerEmptyState.tsx

use css::ExpressionPickerShared as styles;
use icons::{Icon, IconRef};
use view::prelude::*;

#[component]
pub fn PickerEmptyState(icon: IconRef, title: Str, description: Str) -> Node {
    jsx! {
        <div className={styles::emptyState} data-flx="channel.picker-empty-state.div">
            <div className={styles::emptyStateContent} data-flx="channel.picker-empty-state.div--2">
                <Icon icon={icon} className={styles::emptyStateIcon} data-flx="channel.picker-empty-state.icon" />
                <div className={styles::emptyStateTextContainer} data-flx="channel.picker-empty-state.div--3">
                    <h3 className={styles::emptyStateTitle} data-flx="channel.picker-empty-state.h3">{title}</h3>
                    <p className={styles::emptyStateDescription} data-flx="channel.picker-empty-state.p">{description}</p>
                </div>
            </div>
        </div>
    }
}
