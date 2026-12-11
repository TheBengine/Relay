//! Media the client loads from the bridge: attachments Relay's core has
//! decrypted, voice messages as Ogg Opus, link-preview images and GIFs.
//! All of it is served on the page's own origin under `/media/...`.
use relay_protocol::{voice_clip, Attachment};

pub const OGG_OPUS: &str = "audio/ogg; codecs=opus";

/// What a `/media/...` path asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaRequest {
    /// `/media/attachments/<attachment snowflake>`
    Attachment(String),
    /// `/media/previews/<hash>`: a link-preview image the bridge cached.
    Preview(String),
    /// `/media/gifs/<id>`: a GIF fetched through Relay's GIF backend.
    Gif(String),
    /// `/media/saved/<snowflake>`: a file in this PC's saved-media folder.
    Saved(String),
    /// `/media/clips/<token>`: the voice message just recorded, as Ogg Opus.
    Clip(String),
}

// The client passes media URLs through `new URL(...)` to add size options
// (`messaging/utils/MediaProxyUtils.ts`), so they must be absolute: `origin`
// is the page's own origin, as in the discovery document.

fn url(origin: &str, kind: &str, id: &str) -> String {
    format!("{}/media/{kind}/{id}", origin.trim_end_matches('/'))
}

pub fn attachment_url(origin: &str, snowflake: &str) -> String {
    url(origin, "attachments", snowflake)
}

pub fn preview_url(origin: &str, hash: &str) -> String {
    url(origin, "previews", hash)
}

pub fn gif_url(origin: &str, id: &str) -> String {
    url(origin, "gifs", id)
}

pub fn saved_url(origin: &str, snowflake: &str) -> String {
    url(origin, "saved", snowflake)
}

/// What Fluxer compares to tell that a message's file is in saved media.
/// Relay does not hash files, so the attachment's own id stands in.
pub fn content_hash(attachment_id: &str) -> String {
    format!("relay-attachment:{attachment_id}")
}

pub fn clip_url(origin: &str, token: &str) -> String {
    url(origin, "clips", token)
}

/// Reads a media path, with or without the `/media` prefix (the request
/// sorter removes it). Anything else, including `..` and empty parts, is
/// `None` and answered 404.
pub fn parse(path: &str) -> Option<MediaRequest> {
    let path = path
        .strip_prefix("/media")
        .filter(|rest| rest.starts_with('/'))
        .unwrap_or(path);
    let rest = path.strip_prefix('/')?;
    let (kind, id) = rest.split_once('/')?;
    let safe = !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !safe {
        return None;
    }
    match kind {
        "attachments" if id.bytes().all(|b| b.is_ascii_digit()) => {
            Some(MediaRequest::Attachment(id.to_owned()))
        }
        "saved" if id.bytes().all(|b| b.is_ascii_digit()) => {
            Some(MediaRequest::Saved(id.to_owned()))
        }
        "previews" => Some(MediaRequest::Preview(id.to_owned())),
        "clips" => Some(MediaRequest::Clip(id.to_owned())),
        "gifs" => Some(MediaRequest::Gif(id.to_owned())),
        _ => None,
    }
}

/// A Relay voice message (`voice_clips::is_voice_attachment` in the client).
pub fn is_voice(attachment: &Attachment) -> bool {
    attachment.mime == voice_clip::MIME
        || attachment
            .name
            .rsplit_once('.')
            .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case(voice_clip::EXTENSION))
}

/// The bytes and type to serve for an attachment Relay's core decrypted.
/// Voice clips become Ogg Opus; a clip that does not parse is refused.
pub fn serve(attachment: &Attachment, plain: Vec<u8>) -> Result<(String, Vec<u8>), &'static str> {
    if is_voice(attachment) {
        let clip = voice_clip::VoiceClip::decode(&plain)?;
        return Ok((OGG_OPUS.to_owned(), super::voice::to_ogg_opus(&clip)));
    }
    let mime = if attachment.mime.trim().is_empty() {
        "application/octet-stream"
    } else {
        attachment.mime.as_str()
    };
    Ok((mime.to_owned(), plain))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(name: &str, mime: &str) -> Attachment {
        Attachment {
            id: "a1".into(),
            name: name.into(),
            mime: mime.into(),
            size: 3,
            url: String::new(),
        }
    }

    #[test]
    fn media_paths_parse_and_refuse_tricks() {
        assert_eq!(
            parse("/media/attachments/123"),
            Some(MediaRequest::Attachment("123".into()))
        );
        assert_eq!(
            parse("/media/previews/ab-12_c"),
            Some(MediaRequest::Preview("ab-12_c".into()))
        );
        assert_eq!(
            parse("/media/gifs/xyz"),
            Some(MediaRequest::Gif("xyz".into()))
        );
        for bad in [
            "/media/attachments/abc",
            "/media/attachments/",
            "/media/attachments/1/2",
            "/media/previews/../x",
            "/media/other/1",
            "/api/v1/media/attachments/1",
            "/media/gifs/a%2e",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(
            parse(&saved_url("", "7")),
            Some(MediaRequest::Saved("7".into()))
        );
        assert_eq!(parse("/media/saved/x"), None);
        assert_eq!(
            parse(&attachment_url("", "42")),
            Some(MediaRequest::Attachment("42".into()))
        );
    }

    #[test]
    fn voice_clips_are_served_as_ogg_and_files_as_they_are() {
        let clip = voice_clip::VoiceClip {
            waveform: vec![1, 2],
            packets: vec![vec![31 << 3, 1, 2]; 3],
        };
        let voice = attachment("Voice message.rvc", voice_clip::MIME);
        assert!(is_voice(&voice));
        assert!(is_voice(&attachment("x.RVC", "application/octet-stream")));
        let (mime, bytes) = serve(&voice, clip.encode().unwrap()).unwrap();
        assert_eq!(mime, OGG_OPUS);
        assert!(bytes.starts_with(b"OggS"));
        assert!(serve(&voice, b"not a clip".to_vec()).is_err());
        let photo = attachment("a.png", "image/png");
        assert_eq!(
            serve(&photo, vec![1, 2, 3]).unwrap(),
            ("image/png".to_owned(), vec![1, 2, 3])
        );
        assert_eq!(
            serve(&attachment("a", " "), vec![]).unwrap().0,
            "application/octet-stream"
        );
    }
}
