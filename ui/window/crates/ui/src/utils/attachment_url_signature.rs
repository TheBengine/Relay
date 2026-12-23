// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/AttachmentCdnUrl.ts: `readAttachmentUrlSignature`

/// When the signature of an address stops working, in milliseconds since 1970; `None` without a whole signature.
pub fn attachment_url_expires_at(url: &str) -> Option<f64> {
    let head = url.split('#').next().unwrap_or_default();
    let query = head.split_once('?').map_or("", |(_, query)| query);
    let values = |wanted: &str| {
        let fields = query.split('&').map(|field| field.split_once('=').unwrap_or((field, "")));
        fields.filter(|(name, _)| form_decoded(name) == wanted).map(|(_, value)| value).collect::<Vec<_>>()
    };
    let one = |wanted| <[&str; 1]>::try_from(values(wanted)).ok().map(|[value]| value);
    let (ex, is, hm) = (one("ex")?, one("is")?, one("hm")?);
    if !is_hex(is, 8) || !is_hex(hm, 64) {
        return None;
    }
    match values("uc")[..] {
        // A picture out of a downloaded data package.
        ["dp"] if ex == "0" => Some(f64::INFINITY),
        [] if is_hex(ex, 8) => i64::from_str_radix(ex, 16).ok().map(|seconds| seconds as f64 * 1000.0),
        _ => None,
    }
}

/// `decodeURIComponent` with `+` for a space; the name as it stands where that fails.
fn form_decoded(name: &str) -> String {
    if !name.contains(['%', '+']) {
        return name.to_owned();
    }
    base::text::decode_uri_component(&name.replace('+', " ")).unwrap_or_else(|| name.to_owned())
}

fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_signatures_only() {
        let hm = "a".repeat(64);
        let url = |ex: &str, more: &str| format!("https://x/attachments/1/2/a.png?ex={ex}&is=00000001&hm={hm}{more}");
        assert_eq!(attachment_url_expires_at(&url("0000000a", "")), Some(10_000.0));
        assert_eq!(attachment_url_expires_at(&url("0000000a", "#x")), Some(10_000.0));
        assert_eq!(attachment_url_expires_at(&url("0", "&uc=dp")), Some(f64::INFINITY));
        assert_eq!(attachment_url_expires_at(&url("0", "")), None);
        assert_eq!(attachment_url_expires_at(&url("0000000a", "&ex=0000000b")), None);
        assert_eq!(attachment_url_expires_at("https://x/a.png"), None);
    }
}
