// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/AutocompleteMemePreview.tsx and
// AutocompleteEmojiIcon, AutocompleteStickerIcon in AutocompleteEmoji.tsx

use base::wire::FavoriteMeme;
use css::AutocompleteEmoji as styles;
use icons::{Icon, MusicNoteIcon, Weight};
use shared::use_animated_media_playback::use_animated_media_video_playback;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use shared::use_sticker_animation::use_sticker_animation;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::expressions::guild_sticker::GuildSticker;
use state::expressions::skin_tone_utils::get_emoji_display_data;
use state::messaging::media_proxy_utils::build_static_gif_preview_url;
use state::user::avatar_utils::get_sticker_url;
use std::rc::Rc;
use view::prelude::*;

#[component]
pub fn AutocompleteEmojiIcon(emoji: Rc<FlatEmoji>) -> Node {
    let moves = use_should_animate(ShouldAnimateKind::Emoji, emoji.animated, false, false);
    let url = match emoji.id {
        Some(id) => build_custom_emoji_url(id, moves && emoji.animated, None),
        None => get_emoji_display_data(&emoji).url.unwrap_or_default(),
    };
    jsx! {
        <img draggable="false" className={styles::emojiIcon} src={url} alt={emoji.name.clone()} aria-hidden="true"
            data-flx="channel.autocomplete-emoji.emoji-icon" />
    }
}

/// `area`: the list it stands in, `emoji` or `sticker`.
#[component]
pub fn AutocompleteStickerIcon(sticker: Rc<GuildSticker>, is_interacting: bool, area: &'static str) -> Node {
    let (moves, _) = use_sticker_animation(true, Some(is_interacting), sticker.animated);
    let url = get_sticker_url(sticker.id, moves, Some(sticker.animated), Some(320));
    jsx! {
        <div className={styles::stickerIconWrapper} data-flx={format!("channel.autocomplete-{area}.sticker-icon-wrapper")}>
            <img draggable="false" className={styles::stickerIcon} src={url} alt={sticker.name.clone()} aria-hidden="true"
                data-flx={format!("channel.autocomplete-{area}.sticker-icon")} />
        </div>
    }
}

#[component]
fn AutocompleteMemeVideo(src: Str) -> Node {
    let video = use_ref(|| None::<web::HtmlVideoElement>);
    let may_play = use_animated_media_video_playback(video, true, true, true);
    jsx! {
        <video ref={video} className={styles::memeVideo} muted={true} autoPlay={may_play} loop={true} playsInline={true}
            preload="auto" src={src} data-flx="channel.autocomplete-meme-preview.meme-video" />
    }
}

#[component]
pub fn AutocompleteMemePreview(meme: Rc<FavoriteMeme>) -> Node {
    let kind = meme.content_type.to_lowercase();
    let is_audio = kind.starts_with("audio/");
    let is_video = kind.starts_with("video/");
    let moves = is_video || (!is_audio && kind.contains("gif"));
    let may_move = use_should_animate(ShouldAnimateKind::Gif, moves, false, false);
    if is_audio {
        return jsx! {
            <div className={styles::audioIconWrapper} data-flx="channel.autocomplete-meme-preview.audio-icon-wrapper">
                <Icon icon={MusicNoteIcon::ICON} className={styles::audioIcon} weight={Weight::Fill}
                    data-flx="channel.autocomplete-meme-preview.audio-icon" />
            </div>
        };
    }
    if is_video && may_move {
        return jsx! { <AutocompleteMemeVideo src={meme.url.clone()} /> };
    }
    let src = if moves && !may_move { build_static_gif_preview_url(&meme.url, None, None) } else { meme.url.clone() };
    jsx! {
        <img draggable="false" className={styles::memeIcon} src={src} alt={meme.name.clone()} aria-hidden="true"
            data-flx="channel.autocomplete-meme-preview.meme-icon" />
    }
}
