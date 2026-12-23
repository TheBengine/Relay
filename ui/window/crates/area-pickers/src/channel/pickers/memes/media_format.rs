// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/memes/MediaFormat.ts

use base::Str;
use state::expressions::favorite_meme::FavoriteMeme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentType {
    #[default]
    All,
    Image,
    Video,
    Audio,
    Gif,
}

pub fn get_file_extension(filename: &str, content_type: &str) -> Str {
    let extension = filename.rsplit('.').next().unwrap_or_default().to_uppercase();
    if !extension.is_empty() && extension.encode_utf16().count() <= 4 {
        return extension.into();
    }
    let kind = content_type.split_once('/').and_then(|(_, kind)| kind.split(';').next());
    kind.filter(|kind| !kind.is_empty()).map_or("FILE".into(), |kind| kind.to_uppercase().into())
}

pub fn is_of_content_type(meme: &FavoriteMeme, filter: ContentType) -> bool {
    let content_type = meme.content_type.to_lowercase();
    let is_gif = content_type.contains("gif");
    match filter {
        ContentType::All => true,
        ContentType::Image => content_type.starts_with("image/") && !is_gif && !meme.is_gifv,
        ContentType::Video => content_type.starts_with("video/") && !meme.is_gifv,
        ContentType::Audio => content_type.starts_with("audio/"),
        ContentType::Gif => is_gif || meme.is_gifv,
    }
}

#[test]
fn extensions() {
    let of = |name, kind| get_file_extension(name, kind).to_string();
    assert_eq!([of("a.b.mp3", "audio/mpeg"), of("noise", "audio/ogg; codecs=opus")], ["MP3", "OGG"]);
    assert_eq!([of("a", ""), of("picture.jpegxl", "nothing")], ["A", "FILE"]);
}
