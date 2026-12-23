// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/SilentMessagePrefix.ts

use crate::core::wide::{is_space, Wide};

const TOKEN: &str = "@silent";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SilentMessagePrefix {
    pub token_start: i32,
    pub token_end: i32,
    pub end: i32,
}

/// `/^(\s*)(@silent)(?:\s|$)/`
pub fn parse_silent_message_prefix(content: &Wide) -> Option<SilentMessagePrefix> {
    let rest = content.trim_start();
    if !rest.starts_with(TOKEN) {
        return None;
    }
    let token_start = content.len() - rest.len();
    let token_end = token_start + TOKEN.len() as i32;
    let end = match content.at(token_end) {
        None => token_end,
        Some(unit) if is_space(unit) => token_end + 1,
        Some(_) => return None,
    };
    Some(SilentMessagePrefix { token_start, token_end, end })
}
