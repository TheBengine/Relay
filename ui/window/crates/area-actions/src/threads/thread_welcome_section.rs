// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/ThreadWelcomeSection.tsx

use super::channel_icon;
use base::tr;
use css::ThreadWelcomeSection as styles;
use state::forum::forum_channel_utils::get_post_forum;
use state::user::nickname_utils::get_nickname;
use state::{users, Channel};
use std::rc::Rc;
use view::prelude::*;

#[component]
pub fn ThreadWelcomeSection(thread: Rc<Channel>) -> Node {
    let owner = thread.owner_id.filter(|_| get_post_forum(&thread).is_none()).and_then(|id| users().get_user(id));
    jsx! {
        <div className={styles::container} data-flx="threads.thread-welcome-section.container">
            <div className={styles::icon} data-flx="threads.thread-welcome-section.icon">
                {channel_icon(&thread, styles::iconGlyph, "threads.thread-welcome-section.icon-glyph")}
            </div>
            <h1 className={styles::heading} data-flx="threads.thread-welcome-section.heading">{thread.name.clone()}</h1>
            {owner.map(|owner| jsx! {
                <p className={styles::description} data-flx="threads.thread-welcome-section.description">
                    {tr!("Started by {name}", name = get_nickname(&owner, thread.guild_id, Some(thread.id)))}
                </p>
            })}
        </div>
    }
}
