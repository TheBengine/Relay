//! Embeds: GIF messages and link previews in Fluxer's `MessageEmbedResponse`
//! shape. Pictures are served by the bridge (`media`), so the page never
//! loads anything from the linked site or GIPHY.
use super::{inbox, media};
use relay_protocol::chat_features::LinkPreview;
use serde_json::{json, Value};

/// `MessageAttachmentFlags.IS_ANIMATED`
/// (`packages/constants/src/ChannelConstants.ts`).
pub const IS_ANIMATED: u32 = 1 << 5;
/// GIPHY's `fixed_width`, which Relay's GIF backend loads.
const GIF_SIZE: u32 = 200;

/// A message that is only a GIPHY link, as the egui client sends GIFs, shows
/// the GIF. Fluxer draws an animated `image` embed (`ChannelEmbed.tsx`).
pub fn gif_embed(origin: &str, content: &str) -> Option<Value> {
    let link = content.trim();
    if link.split_whitespace().count() != 1 {
        return None;
    }
    let id = inbox::gif_id(link)?;
    Some(json!({
        "type": "image",
        "url": link,
        "thumbnail": {
            "url": link,
            "proxy_url": media::gif_url(origin, &id),
            "content_type": "image/gif",
            "width": GIF_SIZE,
            "height": GIF_SIZE,
            "flags": IS_ANIMATED,
        },
    }))
}

/// A short, path-safe key for a link's preview picture, used in
/// `/media/previews/<key>` (64-bit FNV-1a of the link, in hex).
pub fn preview_key(link: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in link.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// A link preview Relay's core fetched (`Update::LinkPreview`). `has_image`
/// says whether the core returned the picture, which the bridge then serves
/// under `preview_key(link)`.
pub fn link_embed(origin: &str, link: &str, preview: &LinkPreview, has_image: bool) -> Value {
    let mut embed = json!({
        "type": "link",
        "url": link,
    });
    let text = |value: &str| (!value.trim().is_empty()).then(|| value.trim().to_owned());
    if let Some(title) = text(&preview.title) {
        embed["title"] = json!(title);
    }
    if let Some(description) = text(&preview.description) {
        embed["description"] = json!(description);
    }
    if let Some(site) = text(&preview.site_name) {
        embed["provider"] = json!({"name": site});
    }
    if has_image {
        if let Some(image) = preview.image_url.as_deref() {
            embed["thumbnail"] = json!({
                "url": image,
                "proxy_url": media::preview_url(origin, &preview_key(link)),
                "width": preview.image_width,
                "height": preview.image_height,
                "flags": 0,
            });
        }
    }
    embed
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: &str = "http://127.0.0.1:47800";

    #[test]
    fn a_giphy_link_alone_is_an_animated_image() {
        let embed = gif_embed(ORIGIN, " https://giphy.com/gifs/funny-abc123 ").unwrap();
        assert_eq!(embed["type"], "image");
        assert_eq!(embed["thumbnail"]["flags"], IS_ANIMATED);
        assert_eq!(
            embed["thumbnail"]["proxy_url"],
            format!("{ORIGIN}/media/gifs/abc123")
        );
        assert_eq!(
            gif_embed(ORIGIN, "look https://giphy.com/gifs/abc123"),
            None
        );
        assert_eq!(gif_embed(ORIGIN, "https://example.com/a.gif"), None);
    }

    #[test]
    fn link_previews_point_pictures_at_the_bridge() {
        let preview = LinkPreview {
            url: "https://example.com/a".into(),
            site_name: "Example".into(),
            title: " A page ".into(),
            description: String::new(),
            image_url: Some("https://example.com/i.png".into()),
            image_width: Some(640),
            image_height: Some(320),
        };
        let link = "https://example.com/a";
        let embed = link_embed(ORIGIN, link, &preview, true);
        assert_eq!(embed["title"], "A page");
        assert_eq!(embed.get("description"), None);
        assert_eq!(embed["provider"]["name"], "Example");
        assert_eq!(
            embed["thumbnail"]["proxy_url"],
            media::preview_url(ORIGIN, &preview_key(link))
        );
        assert_eq!(
            media::parse(&format!("/media/previews/{}", preview_key(link))),
            Some(media::MediaRequest::Preview(preview_key(link)))
        );
        assert_eq!(
            link_embed(ORIGIN, link, &preview, false).get("thumbnail"),
            None
        );
        assert_ne!(preview_key("a"), preview_key("b"));
        assert_eq!(preview_key("a").len(), 16);
    }
}
