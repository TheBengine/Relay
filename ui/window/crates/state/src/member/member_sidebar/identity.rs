// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/utils/MemberListIdentity.ts

use crate::channel::channel::Channel;
use crate::guild::guild::Guild;
use base::{Permissions, Str};

const OPEN_MEMBER_LIST_IDENTITY: &str = "everyone";
const SCRAMBLE_A: u32 = 0xcc9e_2d51;
const SCRAMBLE_B: u32 = 0x1b87_3593;
const BLEND_A: u32 = 0x85eb_ca6b;
const BLEND_B: u32 = 0xc2b2_ae35;
const CHAIN_ADDEND: u32 = 0xe654_6b64;

fn scramble(value: u32) -> u32 {
    value.wrapping_mul(SCRAMBLE_A).rotate_left(15).wrapping_mul(SCRAMBLE_B)
}

/// The hash (MurmurHash3) by which the server names a list with rules of its own.
fn fingerprint_identity_tokens(tokens: &str) -> u32 {
    let bytes = tokens.as_bytes();
    let little_endian = |chunk: &[u8]| chunk.iter().rev().fold(0u32, |sum, byte| sum << 8 | u32::from(*byte));
    let mut accumulator = 0u32;
    let blocks = bytes.chunks_exact(4);
    let remainder = blocks.remainder();
    for block in blocks {
        accumulator ^= scramble(little_endian(block));
        accumulator = accumulator.rotate_left(13).wrapping_mul(5).wrapping_add(CHAIN_ADDEND);
    }
    if !remainder.is_empty() {
        accumulator ^= scramble(little_endian(remainder));
    }
    accumulator ^= bytes.len() as u32;
    accumulator = (accumulator ^ accumulator >> 16).wrapping_mul(BLEND_A);
    accumulator = (accumulator ^ accumulator >> 13).wrapping_mul(BLEND_B);
    accumulator ^ accumulator >> 16
}

fn is_viewable_without_overrides(guild: Option<&Guild>, channel: &Channel) -> bool {
    let everyone = guild.and_then(|guild| guild.role(guild.id));
    everyone.is_some_and(|role| role.permissions.contains(Permissions::VIEW_CHANNEL))
        && !channel.permission_overwrites.iter().any(|one| one.deny.contains(Permissions::VIEW_CHANNEL))
}

fn build_identity_tokens(channel: &Channel) -> String {
    let mut tokens: Vec<String> = channel
        .permission_overwrites
        .iter()
        .filter_map(|one| {
            if one.allow.contains(Permissions::VIEW_CHANNEL) {
                Some(format!("allow:{}", one.id))
            } else {
                one.deny.contains(Permissions::VIEW_CHANNEL).then(|| format!("deny:{}", one.id))
            }
        })
        .collect();
    tokens.sort();
    tokens.join(",")
}

/// Channels that the same people can see share one list.
pub fn derive_member_list_identity(guild: Option<&Guild>, channel: Option<&Channel>) -> Str {
    match channel {
        Some(channel) if !is_viewable_without_overrides(guild, channel) => {
            fingerprint_identity_tokens(&build_identity_tokens(channel)).to_string().into()
        }
        _ => Str::Static(OPEN_MEMBER_LIST_IDENTITY),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprints() {
        // The known answers of MurmurHash3 x86 32 with seed 0.
        assert_eq!(fingerprint_identity_tokens(""), 0);
        assert_eq!(fingerprint_identity_tokens("hello"), 0x248b_fa47);
        assert_eq!(fingerprint_identity_tokens("hello, world"), 0x149b_bb7f);
        assert_eq!(fingerprint_identity_tokens("The quick brown fox jumps over the lazy dog"), 0x2e4f_f723);
    }
}
