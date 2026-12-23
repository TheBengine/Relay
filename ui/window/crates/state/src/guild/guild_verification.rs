// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildVerification.ts and packages/constants/src/GuildVerificationRules.ts

use crate::guild::guild::Guild;
use crate::guild::self_assignable_roles::{get_self_assignable_role_ids, holds_role_outside};
use crate::member::guild_member::GuildMember;
use crate::user::account_gates::{can_perform, AccountGateResult, TierGateDenial};
use crate::user::user::User;
use base::constants::account_tier_constants::tier_gated_actions;
use base::constants::guild_constants::{guild_features, guild_operations, guild_verification_level};
use base::Id;
use rx::ObsMap;
use std::cell::RefCell;
use std::collections::HashMap;
use view::Timer;

const GUILD_VERIFICATION_MIN_ACCOUNT_AGE_MS: f64 = 5.0 * 60.0 * 1000.0;
const GUILD_VERIFICATION_MIN_MEMBERSHIP_MS: f64 = 10.0 * 60.0 * 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerificationFailureReason {
    AccountGate,
    AccountTooNew,
    NotMemberLongEnough,
    SendMessageDisabled,
    TimedOut,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VerificationStatus {
    pub can_access: bool,
    pub reason: Option<VerificationFailureReason>,
    pub verification_ends_at: Option<f64>,
    pub account_gate: Option<TierGateDenial>,
}
impl VerificationStatus {
    fn open() -> Self {
        Self { can_access: true, ..Default::default() }
    }
    fn closed(reason: VerificationFailureReason, ends_at: Option<f64>) -> Self {
        Self { reason: Some(reason), verification_ends_at: ends_at, ..Default::default() }
    }
}

fn account_gate_status(user: Option<&User>, action: &'static str) -> Option<VerificationStatus> {
    match can_perform(user, action, false) {
        AccountGateResult::Allowed { .. } => None,
        AccountGateResult::Denied(gate) => Some(VerificationStatus {
            account_gate: Some(gate),
            ..VerificationStatus::closed(VerificationFailureReason::AccountGate, None)
        }),
    }
}

pub fn get_effective_guild_verification_level(verification_level: u32, is_discoverable: bool) -> u32 {
    let level = verification_level.min(guild_verification_level::HIGH);
    if is_discoverable {
        level.max(guild_verification_level::LOW)
    } else {
        level
    }
}

fn get_guild_verification_wait(
    level: u32,
    account_created_at: f64,
    member_joined_at: Option<f64>,
    now: f64,
) -> Option<(VerificationFailureReason, f64)> {
    if level >= guild_verification_level::MEDIUM {
        let ends_at = account_created_at + GUILD_VERIFICATION_MIN_ACCOUNT_AGE_MS;
        if ends_at > now {
            return Some((VerificationFailureReason::AccountTooNew, ends_at));
        }
    }
    let ends_at = member_joined_at.filter(|_| level >= guild_verification_level::HIGH)? + GUILD_VERIFICATION_MIN_MEMBERSHIP_MS;
    (ends_at > now).then_some((VerificationFailureReason::NotMemberLongEnough, ends_at))
}

fn compute_verification_level_status(guild: &Guild, user: &User, member: Option<&GuildMember>, now: f64) -> VerificationStatus {
    let discoverable = guild.has_feature(guild_features::DISCOVERABLE);
    let level = get_effective_guild_verification_level(guild.verification_level, discoverable);
    let exempt = user.id == guild.owner_id
        || level == guild_verification_level::NONE
        || user.bot
        || member.is_some_and(|member| holds_role_outside(&member.roles, &get_self_assignable_role_ids(guild)));
    if exempt {
        return VerificationStatus::open();
    }
    if let Some(gate) = account_gate_status(Some(user), tier_gated_actions::GUILD_VERIFICATION) {
        return gate;
    }
    match get_guild_verification_wait(level, user.created_at(), member.map(|member| member.joined_at), now) {
        Some((reason, ends_at)) => VerificationStatus::closed(reason, Some(ends_at)),
        None => VerificationStatus::open(),
    }
}

fn compute_message_status(
    guild: &Guild,
    user: &User,
    member: Option<&GuildMember>,
    now: f64,
    level_status: VerificationStatus,
) -> VerificationStatus {
    if let Some(until) = member.and_then(|member| member.communication_disabled_until).filter(|until| *until > now) {
        return VerificationStatus::closed(VerificationFailureReason::TimedOut, Some(until));
    }
    if guild.disabled_operations & guild_operations::SEND_MESSAGE != 0 {
        return VerificationStatus::closed(VerificationFailureReason::SendMessageDisabled, None);
    }
    if user.reports_account_tier() {
        if let Some(gate) = account_gate_status(Some(user), tier_gated_actions::MESSAGE) {
            return gate;
        }
    }
    level_status
}

#[derive(Clone, Debug, PartialEq)]
pub struct GuildVerificationStatuses {
    pub message: VerificationStatus,
    pub level: VerificationStatus,
}

impl GuildVerificationStatuses {
    fn compute(guild: &Guild) -> Self {
        let Some(user) = crate::users().get_current_user() else {
            let message = account_gate_status(None, tier_gated_actions::MESSAGE).unwrap_or_default();
            return Self { message, level: VerificationStatus::open() };
        };
        let member = crate::guild_members().get_member(guild.id, user.id);
        let now = base::time::now();
        let level = compute_verification_level_status(guild, &user, member.as_deref(), now);
        Self { message: compute_message_status(guild, &user, member.as_deref(), now, level.clone()), level }
    }

    /// Milliseconds until something of it ends.
    fn next_recheck_delay(&self, now: f64) -> Option<f64> {
        let waiting = [&self.message, &self.level].into_iter().filter(|status| !status.can_access);
        let delays = waiting.filter_map(|status| Some(status.verification_ends_at? - now)).filter(|delay| *delay > 0.0);
        delays.reduce(f64::min)
    }
}

/// Whether the present user may write in each community yet.
#[derive(Default)]
pub struct GuildVerificationStore {
    statuses: ObsMap<Id, GuildVerificationStatuses>,
    timers: RefCell<HashMap<Id, Timer>>,
}

impl GuildVerificationStore {
    pub fn handle_gateway_ready(&'static self) {
        self.recompute_all();
    }

    pub fn handle_guild_create(&'static self, guild_id: Id) {
        self.recompute_guild(guild_id);
    }

    pub fn handle_guild_update(&'static self, guild_id: Id) {
        self.recompute_guild(guild_id);
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        self.timers.borrow_mut().remove(&guild_id);
        self.statuses.remove(&guild_id);
    }

    pub fn handle_guild_member_update(&'static self, guild_id: Id) {
        self.recompute_guild(guild_id);
    }

    pub fn handle_user_update(&'static self) {
        self.recompute_all();
    }

    fn recompute_all(&'static self) {
        rx::untracked(|| {
            let guilds = crate::guilds().get_guilds();
            let statuses: Vec<_> = guilds.iter().map(|guild| (guild.id, GuildVerificationStatuses::compute(guild))).collect();
            self.timers.borrow_mut().clear();
            statuses.iter().for_each(|(id, status)| self.look_again(*id, status));
            self.statuses.replace(statuses);
        });
    }

    fn recompute_guild(&'static self, guild_id: Id) {
        rx::untracked(|| {
            let Some(guild) = crate::guilds().get_guild(guild_id) else { return };
            let status = GuildVerificationStatuses::compute(&guild);
            self.look_again(guild_id, &status);
            self.statuses.insert(guild_id, status);
        });
    }

    fn look_again(&'static self, guild_id: Id, status: &GuildVerificationStatuses) {
        let delay = status.next_recheck_delay(base::time::now());
        // More than the browser can wait for is looked at again on the way.
        let timer = delay.map(|delay| Timer::after(delay.min(i32::MAX.into()).ceil() as i32, move || self.recompute_guild(guild_id)));
        let mut timers = self.timers.borrow_mut();
        let old = match timer {
            Some(timer) => timers.insert(guild_id, timer),
            None => timers.remove(&guild_id),
        };
        drop(timers);
        // When this runs in the old timer itself, it may only go afterwards.
        if let Some(old) = old {
            view::spawn(async move { drop(old) });
        }
    }

    pub fn can_access_guild(&self, guild_id: Id) -> bool {
        self.statuses.with(&guild_id, |status| status.is_none_or(|status| status.message.can_access))
    }

    pub fn get_verification_status(&self, guild_id: Id) -> Option<VerificationStatus> {
        self.statuses.get(&guild_id).map(|status| status.message)
    }

    pub fn get_verification_level_status(&self, guild_id: Id) -> VerificationStatus {
        self.statuses.get(&guild_id).map_or_else(VerificationStatus::open, |status| status.level)
    }

    pub fn get_failure_reason(&self, guild_id: Id) -> Option<VerificationFailureReason> {
        self.get_verification_status(guild_id)?.reason
    }
}

rx::store!(pub fn guild_verification() -> GuildVerificationStore = GuildVerificationStore::default(););

#[cfg(test)]
mod tests {
    use super::*;
    use VerificationFailureReason::*;

    #[test]
    fn waits() {
        let wait = |level, created, joined| get_guild_verification_wait(level, created, joined, 1_000_000.0);
        assert_eq!(wait(1, 1_000_000.0, None), None);
        assert_eq!(wait(2, 900_000.0, None), Some((AccountTooNew, 1_200_000.0)));
        assert_eq!(wait(2, 0.0, Some(900_000.0)), None);
        assert_eq!(wait(3, 0.0, Some(900_000.0)), Some((NotMemberLongEnough, 1_500_000.0)));
        assert_eq!(wait(3, 0.0, None), None);
        assert_eq!(get_effective_guild_verification_level(9, false), 3);
        assert_eq!(get_effective_guild_verification_level(0, true), 1);
    }

    #[test]
    fn looks_again_at_the_first_end() {
        let closed = |at| VerificationStatus::closed(TimedOut, at);
        let next = |message, level| GuildVerificationStatuses { message, level }.next_recheck_delay(100.0);
        assert_eq!(next(closed(Some(500.0)), closed(Some(300.0))), Some(200.0));
        assert_eq!(next(closed(Some(50.0)), closed(None)), None);
        assert_eq!(next(VerificationStatus::open(), closed(Some(101.0))), Some(1.0));
    }
}
