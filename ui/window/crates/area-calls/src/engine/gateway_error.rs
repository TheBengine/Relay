// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/engine/MediaEngineFacadeStateMachine.ts (what follows from an error of the server)

use base::constants::gateway_constants::gateway_error_codes as codes;
use base::Id;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GatewayErrorTold {
    TimedOut,
    ConnectionLimit,
    E2eeRequired,
    UnclaimedAccount,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct GatewayErrorDecision {
    pub clear_viewer_stream_keys: bool,
    pub abort_connection: bool,
    pub unavailable_channel: Option<Id>,
    pub disconnect: bool,
    pub told: Option<GatewayErrorTold>,
}

const UNAVAILABLE: [&str; 3] = [codes::VOICE_CHANNEL_NOT_FOUND, codes::VOICE_INVALID_CHANNEL_TYPE, codes::VOICE_GUILD_NOT_FOUND];
const ABORTS_CONNECTING: [&str; 2] = [codes::VOICE_CONNECTION_NOT_FOUND, codes::VOICE_TOKEN_FAILED];
const ABORTS_BEFORE_CONNECTED: [&str; 9] = [
    codes::VOICE_PERMISSION_DENIED,
    codes::VOICE_CHANNEL_FULL,
    codes::VOICE_CONNECTION_LIMIT_REACHED,
    codes::VOICE_MEMBER_TIMED_OUT,
    codes::VOICE_UNCLAIMED_ACCOUNT,
    codes::VOICE_ACCOUNT_VERIFICATION_REQUIRED,
    codes::VOICE_E2_EE_REQUIRED,
    codes::VOICE_P2_P_CONSENT_REQUIRED,
    codes::VOICE_P2_P_UNAVAILABLE,
];

/// `None`: it is not about the call.
pub fn select_gateway_error_decision(code: &str, connecting: bool, connected: bool, channel: Option<Id>) -> Option<GatewayErrorDecision> {
    let unavailable = UNAVAILABLE.contains(&code);
    let aborts_connecting = ABORTS_CONNECTING.contains(&code);
    let aborts_before = ABORTS_BEFORE_CONNECTED.contains(&code);
    if !unavailable && !aborts_connecting && !aborts_before {
        return None;
    }
    if unavailable && connecting && !connected {
        return Some(GatewayErrorDecision {
            clear_viewer_stream_keys: true,
            abort_connection: true,
            unavailable_channel: channel,
            ..Default::default()
        });
    }
    let abort = connecting && (aborts_connecting || (!connected && aborts_before));
    Some(GatewayErrorDecision {
        clear_viewer_stream_keys: abort,
        abort_connection: abort,
        unavailable_channel: channel.filter(|_| unavailable),
        disconnect: unavailable && channel.is_some(),
        told: match code {
            codes::VOICE_MEMBER_TIMED_OUT => Some(GatewayErrorTold::TimedOut),
            codes::VOICE_CONNECTION_LIMIT_REACHED => Some(GatewayErrorTold::ConnectionLimit),
            codes::VOICE_E2_EE_REQUIRED => Some(GatewayErrorTold::E2eeRequired),
            codes::VOICE_UNCLAIMED_ACCOUNT | codes::VOICE_ACCOUNT_VERIFICATION_REQUIRED => Some(GatewayErrorTold::UnclaimedAccount),
            _ => None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_follows() {
        let channel = Some(Id(4));
        assert_eq!(select_gateway_error_decision("RATE_LIMITED", true, false, channel), None);
        let gone = select_gateway_error_decision(codes::VOICE_CHANNEL_NOT_FOUND, true, false, channel).expect("about calls");
        assert!(gone.abort_connection && !gone.disconnect && gone.unavailable_channel == channel);
        let gone = select_gateway_error_decision(codes::VOICE_CHANNEL_NOT_FOUND, false, true, channel).expect("about calls");
        assert!(!gone.abort_connection && gone.disconnect);
        let late = select_gateway_error_decision(codes::VOICE_MEMBER_TIMED_OUT, false, true, channel).expect("about calls");
        assert!(!late.abort_connection && late.told == Some(GatewayErrorTold::TimedOut));
    }
}
