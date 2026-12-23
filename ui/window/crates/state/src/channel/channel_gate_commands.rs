// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/commands/ChannelGateCommands.tsx

use crate::guild::guild_mature_content_agree::{AgreementScope, MatureContentGateReason};
use crate::slots::{self, ChannelAccessGate};
use crate::{channels, guild_mature_content_agree, Channel};
use base::{Id, Str};
use rx::untracked;
use std::rc::Rc;

#[derive(Clone, Default)]
pub struct ChannelGateTarget {
    pub channel: Option<Rc<Channel>>,
    pub channel_id: Option<Id>,
    pub guild_id: Option<Id>,
    pub on_confirm: Option<Rc<dyn Fn()>>,
}

/// With the names of the source, so that the same gate has the same key.
fn get_channel_gate_key(channel_id: Option<Id>, guild_id: Option<Id>, reason: MatureContentGateReason) -> Str {
    let resolved = guild_mature_content_agree().get_resolved_context(channel_id, guild_id);
    let reason = match reason {
        MatureContentGateReason::None => "none",
        MatureContentGateReason::MatureContentCheckRequired => "mature_content_check_required",
        MatureContentGateReason::ConsentRequired => "consent_required",
    };
    let scope = match resolved.scope {
        AgreementScope::Channel => "channel",
        AgreementScope::Category => "category",
        AgreementScope::Guild => "guild",
    };
    let of = resolved.scope_id.or(resolved.channel_id).or(resolved.guild_id).or(channel_id).or(guild_id);
    let of = of.map_or_else(|| "unknown".to_string(), |id| id.to_string());
    format!("channel-access-gate:{reason}:{scope}:{of}").into()
}

/// Whether something has to be agreed to first; then the person is asked.
pub fn prompt_for_channel_gate(target: ChannelGateTarget) -> bool {
    let gate = untracked(|| {
        let channel = match target.channel_id {
            Some(id) => channels().get_channel(id),
            None => target.channel,
        };
        let channel_id = target.channel_id.or(channel.as_ref().map(|channel| channel.id));
        let guild_id = target.guild_id.or(channel.as_ref().and_then(|channel| channel.guild_id));
        let reason = guild_mature_content_agree().get_gate_reason(channel_id, guild_id);
        let key = get_channel_gate_key(channel_id, guild_id, reason);
        ChannelAccessGate { channel, channel_id, guild_id, reason, on_confirm: target.on_confirm, key }
    });
    if gate.reason == MatureContentGateReason::None {
        return false;
    }
    slots::CHANNEL_ACCESS_GATE.call(gate);
    true
}
