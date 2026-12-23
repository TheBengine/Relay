// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/VerificationBarrier.tsx

use super::barriers::Barrier;
use base::time::now;
use state::guild::guild_verification::VerificationFailureReason as Reason;
use state::slots::BarrierKind;
use state::{guild_verification, Channel};
use std::rc::Rc;
use view::prelude::*;

/// Why somebody may not write in this community yet.
#[component]
pub fn VerificationBarrier(channel: Rc<Channel>) -> Node {
    let status = channel.guild_id.and_then(|guild| guild_verification().get_verification_status(guild));
    let Some(status) = status.filter(|status| !status.can_access) else { return Node::Empty };
    let remaining = status.verification_ends_at.map_or(0.0, |ends_at| (ends_at - now()).max(0.0));
    let kind = match status.reason {
        Some(Reason::AccountTooNew) => BarrierKind::AccountTooNew(remaining),
        Some(Reason::NotMemberLongEnough) => BarrierKind::NotMemberLongEnough(remaining),
        Some(Reason::SendMessageDisabled) => BarrierKind::SendMessageDisabled,
        Some(Reason::TimedOut) => BarrierKind::TimedOut(remaining),
        // Relay's accounts have no steps left to take (`AccountGateBarrier`).
        Some(Reason::AccountGate) | None => BarrierKind::Default,
    };
    jsx! { <Barrier kind={kind} /> }
}
