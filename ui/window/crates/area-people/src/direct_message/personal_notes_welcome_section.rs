// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/direct_message/PersonalNotesWelcomeSection.tsx

use base::{tr, Id};
use css::PersonalNotesWelcomeSection as styles;
use shared::avatars::StatusAwareAvatar;
use state::users;
use ui::Trans;
use view::prelude::*;

#[component]
pub fn PersonalNotesWelcomeSection(user_id: Id) -> Node {
    let Some(user) = users().get_user(user_id) else { return Node::Empty };
    jsx! {
        <div className={styles::welcomeSection} data-flx="channel.direct-message.personal-notes-welcome-section.welcome-section">
            <div className={styles::avatarContainer} data-flx="channel.direct-message.personal-notes-welcome-section.avatar-container">
                <div className={styles::avatarBackground} data-flx="channel.direct-message.personal-notes-welcome-section.avatar-background" />
                <StatusAwareAvatar user={user} size={80} disablePresence={true} className={styles::avatar} />
            </div>
            <h1 className={styles::title} data-flx="channel.direct-message.personal-notes-welcome-section.title">{tr!("Personal notes")}</h1>
            <div className={styles::dividerContainer} data-flx="channel.direct-message.personal-notes-welcome-section.divider-container">
                <svg width="120" height="8" viewBox="0 0 120 8" className={styles::dividerSvg} role="img" aria-label={tr!("Decorative divider")}
                    data-flx="channel.direct-message.personal-notes-welcome-section.divider-svg">
                    <path d="M0,4 C10,0 15,8 25,4 C35,0 40,8 50,4 C60,0 65,8 75,4 C85,0 90,8 100,4 C110,0 115,8 120,4"
                        stroke="currentColor" strokeWidth="1.5" fill="none" data-flx="channel.direct-message.personal-notes-welcome-section.path" />
                </svg>
            </div>
            <p className={styles::description} data-flx="channel.direct-message.personal-notes-welcome-section.description">
                <Trans>{tr!("Your private space for thoughts and reminders")}</Trans>
            </p>
        </div>
    }
}
