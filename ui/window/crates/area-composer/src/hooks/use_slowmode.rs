// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/slowmode/hooks/useSlowmode.ts

use base::Permissions;
use base::constants::limit_constants::CHANNEL_RATE_LIMIT_PER_USER_MAX;
use state::{permission, slowmode, users, Channel};
use view::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlowmodeState {
    pub is_active: bool,
    /// Milliseconds.
    pub remaining: f64,
    pub is_enabled: bool,
    pub is_immune: bool,
}

pub fn has_valid_rate_limit(channel: &Channel) -> bool {
    (1..=CHANNEL_RATE_LIMIT_PER_USER_MAX as u32).contains(&channel.rate_limit_per_user)
}

/// Draws again every second while it counts down.
pub fn use_slowmode(channel: &Channel) -> SlowmodeState {
    let seconds = use_state(|| 0u32);
    let in_guild = channel.guild_id.is_some();
    let can_bypass = !in_guild || permission().can(Permissions::BYPASS_SLOWMODE, channel);
    let is_enabled = in_guild && has_valid_rate_limit(channel);
    let counts = is_enabled && !can_bypass && users().get_current_user().is_some();
    let remaining = if counts { slowmode().get_slowmode_remaining(channel.id, channel.rate_limit_per_user) } else { 0.0 };
    let is_active = remaining > 0.0;
    use_effect(is_active, move || is_active.then(|| Timer::every(1000, move || seconds.update(|second| *second += 1))));
    let _ = seconds.get();
    SlowmodeState { is_active, remaining, is_enabled, is_immune: is_enabled && can_bypass }
}
