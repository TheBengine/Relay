// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/profile/VoiceActivitySection.tsx

use super::voice_activity_card::VoiceActivityCard;
use base::{tr, Id};
use css::VoiceActivitySection as styles;
use state::slots;
use view::prelude::*;

#[component]
pub fn VoiceActivitySection(user_id: Id, on_navigate: Option<Callback>, show_all_activities: bool) -> Node {
    let activities = slots::USER_VOICE_ACTIVITIES.call(user_id);
    let Some(primary) = activities.first() else { return Node::Empty };
    if show_all_activities {
        let cards = activities.iter().map(|activity| jsx! {
            <div key={format!("{}:{}", activity.guild.map_or("dm".to_owned(), |guild| guild.to_string()), activity.channel)}
                className={styles::gridItem} data-flx="user.profile.voice-activity-section.grid-item">
                <VoiceActivityCard activity={activity} onNavigate={&on_navigate} />
            </div>
        });
        return jsx! {
            <div className={styles::section} data-flx="user.profile.voice-activity-section.section">
                <div className={styles::allCallsGrid} data-flx="user.profile.voice-activity-section.all-calls-grid">
                    {cards.collect::<Vec<_>>()}
                </div>
            </div>
        };
    }
    let additional = activities.len() - 1;
    jsx! {
        <div className={styles::section} data-flx="user.profile.voice-activity-section.section--2">
            <VoiceActivityCard activity={primary} onNavigate={on_navigate} />
            {(additional > 0).then(|| jsx! {
                <span className={styles::moreCallsText} data-flx="user.profile.voice-activity-section.more-calls-text">
                    {tr!("{additionalCount, plural, one {And # other call} other {And # other calls}}", additionalCount = additional)}
                </span>
            })}
        </div>
    }
}
