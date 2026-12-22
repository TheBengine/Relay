//! Relay's ten permission bits and Fluxer's forty.
//!
//! Fluxer gets the expanded set, so its own checks (which tab to show, which
//! menu item to offer) agree with what Relay's server will allow. Reading
//! back, only the primary bit of each group counts. Table:
//! `docs/fluxer-ui/server-admin-mapping.md` section 3.
use super::caps::Capabilities;
use relay_protocol::{
    PERMISSION_ADMIN, PERMISSION_CHANNELS, PERMISSION_INVITES, PERMISSION_JOIN, PERMISSION_MEMBERS,
    PERMISSION_MESSAGES, PERMISSION_READ, PERMISSION_ROLES, PERMISSION_SEND, PERMISSION_STREAM,
};

/// Fluxer's bits, from `packages/constants/src/ChannelConstants.ts` (`Permissions`).
pub mod fluxer {
    pub const CREATE_INSTANT_INVITE: u64 = 1 << 0;
    pub const KICK_MEMBERS: u64 = 1 << 1;
    pub const BAN_MEMBERS: u64 = 1 << 2;
    pub const ADMINISTRATOR: u64 = 1 << 3;
    pub const MANAGE_CHANNELS: u64 = 1 << 4;
    pub const MANAGE_GUILD: u64 = 1 << 5;
    pub const ADD_REACTIONS: u64 = 1 << 6;
    pub const VIEW_AUDIT_LOG: u64 = 1 << 7;
    pub const STREAM: u64 = 1 << 9;
    pub const VIEW_CHANNEL: u64 = 1 << 10;
    pub const SEND_MESSAGES: u64 = 1 << 11;
    pub const MANAGE_MESSAGES: u64 = 1 << 13;
    pub const EMBED_LINKS: u64 = 1 << 14;
    pub const ATTACH_FILES: u64 = 1 << 15;
    pub const READ_MESSAGE_HISTORY: u64 = 1 << 16;
    pub const USE_EXTERNAL_EMOJIS: u64 = 1 << 18;
    pub const CONNECT: u64 = 1 << 20;
    pub const SPEAK: u64 = 1 << 21;
    pub const USE_VAD: u64 = 1 << 25;
    pub const MANAGE_ROLES: u64 = 1 << 28;
    pub const MANAGE_WEBHOOKS: u64 = 1 << 29;
    pub const MANAGE_EXPRESSIONS: u64 = 1 << 30;
    pub const REQUEST_TO_SPEAK: u64 = 1 << 32;
    pub const MANAGE_THREADS: u64 = 1 << 34;
    pub const CREATE_PUBLIC_THREADS: u64 = 1 << 35;
    pub const USE_EXTERNAL_STICKERS: u64 = 1 << 37;
    pub const SEND_MESSAGES_IN_THREADS: u64 = 1 << 38;
    pub const MODERATE_MEMBERS: u64 = 1 << 40;
    pub const CREATE_EXPRESSIONS: u64 = 1 << 43;
    pub const SEND_POLLS: u64 = 1 << 49;
    pub const PIN_MESSAGES: u64 = 1 << 51;
    pub const BYPASS_SLOWMODE: u64 = 1 << 52;
    pub const VIEW_CHANNEL_MEMBERS: u64 = 1 << 54;
}

use fluxer::*;

/// The four bits a channel rule can grant.
pub const RELAY_CHANNEL_BITS: u32 =
    PERMISSION_READ | PERMISSION_SEND | PERMISSION_JOIN | PERMISSION_STREAM;

/// The Fluxer bits each Relay bit stands for. The first is the primary one.
fn group(bit: u32, caps: &Capabilities) -> u64 {
    match bit {
        PERMISSION_READ => VIEW_CHANNEL | READ_MESSAGE_HISTORY | VIEW_CHANNEL_MEMBERS,
        PERMISSION_SEND => {
            let mut bits = SEND_MESSAGES
                | ADD_REACTIONS
                | ATTACH_FILES
                | SEND_POLLS
                // Relay's threads follow the channel they hang off.
                | CREATE_PUBLIC_THREADS
                | SEND_MESSAGES_IN_THREADS;
            if caps.link_previews {
                bits |= EMBED_LINKS;
            }
            bits
        }
        PERMISSION_JOIN => CONNECT | SPEAK | USE_VAD | REQUEST_TO_SPEAK,
        PERMISSION_STREAM => STREAM,
        PERMISSION_CHANNELS => {
            let mut bits =
                MANAGE_CHANNELS | MANAGE_THREADS | MANAGE_EXPRESSIONS | CREATE_EXPRESSIONS;
            if caps.webhooks {
                bits |= MANAGE_WEBHOOKS;
            }
            bits
        }
        PERMISSION_MESSAGES => MANAGE_MESSAGES | PIN_MESSAGES | BYPASS_SLOWMODE,
        PERMISSION_MEMBERS => KICK_MEMBERS | BAN_MEMBERS | MODERATE_MEMBERS | VIEW_AUDIT_LOG,
        PERMISSION_INVITES => CREATE_INSTANT_INVITE,
        PERMISSION_ROLES => MANAGE_ROLES,
        PERMISSION_ADMIN => ADMINISTRATOR | MANAGE_GUILD,
        _ => 0,
    }
}

const RELAY_BITS: [u32; 10] = [
    PERMISSION_READ,
    PERMISSION_SEND,
    PERMISSION_JOIN,
    PERMISSION_STREAM,
    PERMISSION_CHANNELS,
    PERMISSION_MESSAGES,
    PERMISSION_MEMBERS,
    PERMISSION_INVITES,
    PERMISSION_ROLES,
    PERMISSION_ADMIN,
];

/// Relay bits to the Fluxer bitfield the client checks against.
pub fn expand(relay: u32, caps: &Capabilities) -> u64 {
    RELAY_BITS
        .iter()
        .filter(|bit| relay & **bit != 0)
        .fold(0, |bits, bit| bits | group(*bit, caps))
}

/// A Fluxer bitfield from the role or overwrite editor back to Relay bits.
/// Only the primary bit of each group counts; everything else is ignored.
pub fn collapse(fluxer: u64) -> u32 {
    let mut relay = 0;
    let pairs: [(u64, u32); 9] = [
        (VIEW_CHANNEL, PERMISSION_READ),
        (SEND_MESSAGES, PERMISSION_SEND),
        (CONNECT, PERMISSION_JOIN),
        (STREAM, PERMISSION_STREAM),
        (MANAGE_CHANNELS, PERMISSION_CHANNELS),
        (MANAGE_MESSAGES, PERMISSION_MESSAGES),
        (CREATE_INSTANT_INVITE, PERMISSION_INVITES),
        (MANAGE_ROLES, PERMISSION_ROLES),
        (ADMINISTRATOR | MANAGE_GUILD, PERMISSION_ADMIN),
    ];
    for (bits, bit) in pairs {
        if fluxer & bits != 0 {
            relay |= bit;
        }
    }
    if fluxer & (KICK_MEMBERS | BAN_MEMBERS | MODERATE_MEMBERS) != 0 {
        relay |= PERMISSION_MEMBERS;
    }
    relay
}

/// The primary bits, one per Relay bit: what the role and overwrite editors
/// should offer (relay-patch on Fluxer's permission list).
pub fn editable(caps: &Capabilities) -> u64 {
    let _ = caps;
    VIEW_CHANNEL
        | SEND_MESSAGES
        | CONNECT
        | STREAM
        | MANAGE_CHANNELS
        | MANAGE_MESSAGES
        | KICK_MEMBERS
        | BAN_MEMBERS
        | MODERATE_MEMBERS
        | CREATE_INSTANT_INVITE
        | MANAGE_ROLES
        | ADMINISTRATOR
}

/// Fluxer sends permission bitfields as decimal strings (64-bit). Numbers
/// are accepted too, and anything else counts as no bits.
pub fn parse(value: &serde_json::Value) -> u64 {
    match value {
        serde_json::Value::String(text) => text.trim().parse().unwrap_or(0),
        serde_json::Value::Number(number) => number.as_u64().unwrap_or(0),
        _ => 0,
    }
}

/// A channel rule as a Fluxer overwrite: what the rule grants is allowed,
/// the other channel bits are denied (Relay's rules replace, never merge).
pub fn overwrite_bits(rule: u32, caps: &Capabilities) -> (u64, u64) {
    let granted = rule & RELAY_CHANNEL_BITS;
    (
        expand(granted, caps),
        expand(RELAY_CHANNEL_BITS & !granted, caps),
    )
}
