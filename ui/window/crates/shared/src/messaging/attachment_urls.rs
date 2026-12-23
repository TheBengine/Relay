// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for messaging/state/AttachmentUrlRefresher.ts, which gives addresses of attachments a new signature:
//! they stay as they are. To be swapped here, in one place.

use base::Str;

/// `AttachmentUrlRefresher.fresh(url, {refreshUnsigned})`
pub fn fresh(url: &str, _refresh_unsigned: bool) -> Str {
    url.to_owned().into()
}

/// `AttachmentUrlRefresher.freshWhenReady`: `None` while a new signature is being fetched.
pub fn fresh_when_ready(url: &str, refresh_unsigned: bool) -> Option<Str> {
    Some(fresh(url, refresh_unsigned))
}

/// `AttachmentUrlRefresher.refresh`
pub async fn refresh(url: &str) -> Str {
    url.to_owned().into()
}

/// `attachmentUrlMayNeedRefresh`
pub fn may_need_refresh(_url: &str) -> bool {
    false
}

/// `stripAttachmentSignature` of messaging/utils/AttachmentCdnUrl.ts.
pub fn strip_signature(url: &str) -> Str {
    let (rest, fragment) = url.split_at(url.find('#').unwrap_or(url.len()));
    let Some((base, query)) = rest.split_once('?') else { return url.to_owned().into() };
    let is_kept = |field: &&str| {
        let name = field.split_once('=').map_or(*field, |(name, _)| name);
        !field.is_empty() && !matches!(name, "ex" | "is" | "hm" | "uc")
    };
    let kept: Vec<&str> = query.split('&').filter(is_kept).collect();
    let mark = if kept.is_empty() { "" } else { "?" };
    format!("{base}{mark}{}{fragment}", kept.join("&")).into()
}
