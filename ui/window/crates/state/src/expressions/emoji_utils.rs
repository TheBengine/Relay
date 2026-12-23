// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/EmojiUtils.ts

use crate::runtime_config;
use base::unicode_emojis::to_code_points;
use base::Str;

const TWEMOJI_VERSION: &str = "2";

pub fn get_twemoji_url(code_points: &str) -> Option<Str> {
    if code_points.is_empty() {
        return None;
    }
    let snapshot = runtime_config().get_snapshot_or_null()?;
    let origin = snapshot.static_cdn_endpoint.trim_end_matches('/');
    Some(format!("{origin}/emoji/{code_points}.svg?v={TWEMOJI_VERSION}").into())
}

pub fn get_emoji_url(unicode: &str) -> Option<Str> {
    get_twemoji_url(&to_code_points(unicode))
}
