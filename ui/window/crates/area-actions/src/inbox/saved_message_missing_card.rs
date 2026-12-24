// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/shared/SavedMessageMissingCard.tsx

use base::tr;
use css::MessagePreview as styles;
use icons::{WarningCircleIcon, Weight};
use ui::FocusRing;
use view::prelude::*;

#[component]
pub fn SavedMessageMissingCard(on_remove: Callback) -> Node {
    jsx! {
        <div className={styles::previewCard} data-flx="app.saved-message-missing-card.div">
            <div className={styles::lostMessageInner} data-flx="app.saved-message-missing-card.div--2">
                <WarningCircleIcon className={styles::lostMessageIcon} weight={Weight::Duotone}
                    data-flx="app.saved-message-missing-card.warning-circle-icon" />
                <p className={styles::lostMessageText} data-flx="app.saved-message-missing-card.p">
                    {tr!("You lost access to this saved message. Remove?")}
                </p>
            </div>
            <div className={styles::actionButtons} data-flx="app.saved-message-missing-card.div--3">
                <FocusRing offset={-2} data-flx="app.saved-message-missing-card.focus-ring">
                    <button type="button" className={styles::actionButton} onClick={move || on_remove.run()}
                        data-flx="app.saved-message-missing-card.button.remove">
                        {tr!("Remove")}
                    </button>
                </FocusRing>
            </div>
        </div>
    }
}
