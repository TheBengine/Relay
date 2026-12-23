// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/CustomEmojiImageUrl.ts

use crate::messaging::media_proxy_utils::set_path_query_params;
use crate::user::avatar_utils::get_emoji_url;
use base::{Id, Str};

pub const CUSTOM_EMOJI_IMAGE_RUNG: u32 = 128;
pub const CUSTOM_EMOJI_ENLARGED_IMAGE_RUNG: u32 = 240;

/// `size`: 128 if nothing is said.
pub fn build_custom_emoji_url(id: Id, animated: bool, size: Option<u32>) -> Str {
    let base = get_emoji_url(id, animated, None);
    if base.is_empty() {
        return base;
    }
    set_path_query_params(&base, &[("size", Some(size.unwrap_or(CUSTOM_EMOJI_IMAGE_RUNG).to_string()))])
}
