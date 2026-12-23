// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for stores and controls other parts do not have yet. Each goes as soon as the real one is there.

use base::Id;
use state::{Channel, User};
use view::prelude::*;

/// P6: `useThreadPanelState`; is a thread, or the form for a new one, open beside this channel?
pub fn is_thread_panel_open(parent: Option<&Channel>) -> bool {
    let Some(parent) = parent.filter(|parent| state::thread_guilds().is_active(parent.guild_id)) else { return false };
    let thread = state::navigation().thread_id().and_then(|id| state::channel_threads().get_thread(id));
    thread.is_some_and(|thread| thread.parent_id == Some(parent.id))
        || state::thread_panel().get_create_target(parent.id).is_some()
}

/// P6: features/threads/components/ThreadHeaderButtons.tsx
pub fn has_threads_button(channel: &Channel) -> bool {
    use base::constants::thread_constants::TEXT_THREAD_PARENT_CHANNEL_TYPES;
    if !state::thread_guilds().is_active(channel.guild_id) {
        return false;
    }
    let kind = match channel.parent_id.filter(|_| channel.is_thread()) {
        Some(parent) => state::channels().get_channel(parent).map(|parent| parent.kind),
        None => Some(channel.kind),
    };
    kind.is_some_and(|kind| TEXT_THREAD_PARENT_CHANNEL_TYPES.contains(&kind))
}

/// P6: features/threads/hooks/useThreadFetchOnMiss.ts; is it still being looked for?
pub fn use_thread_fetch_on_miss(guild: Option<Id>, channel: Option<Id>) -> bool {
    let key = guild.zip(channel).filter(|(guild, _)| state::thread_guilds().is_active(*guild));
    let settled = use_state(|| None::<(Id, Id)>);
    use_effect(key, move || {
        let (guild, channel) = key?;
        let cancelled = std::rc::Rc::new(std::cell::Cell::new(false));
        view::spawn(with!((cancelled) async move {
            state::threads::thread_commands::ensure_thread_loaded(guild, channel).await;
            if !cancelled.get() {
                settled.set(key);
            }
        }));
        Some(move || cancelled.set(true))
    });
    key.is_some() && settled.get() != key
}
// ---- moderation/state/LocalUserSpamOverride.ts ----

/// `LocalUserSpamOverride.isUserMarkedAsSpammer`, without this person's own marks.
pub fn is_user_marked_as_spammer(user: &User) -> bool {
    const SPAMMER: u64 = base::constants::user_constants::public_user_flags::SPAMMER as u64;
    user.flags as u64 & SPAMMER == SPAMMER
}
/// `LocalUserSpamOverride.version`
pub fn spam_override_version() -> u32 {
    0
}
