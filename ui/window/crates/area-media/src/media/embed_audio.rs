// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/media/EmbedAudio.tsx

use super::hooks::{media_button_visibility, use_media_favorite};
use super::media_menu::{open_media_menu, MediaMenu};
use crate::attachments::attachment_utils::ATTACHMENT_CARD_WIDTH;
use crate::messaging::file_download_utils::download;
use crate::messaging::media_viewer_item_utils::MediaKind;
use crate::messaging::names::derive_default_name_from_message;
use crate::place::{MediaPlace, MESSAGE_MEDIA};
use crate::player::inline_audio_player::InlineAudioPlayer;
use css::EmbedAudio as styles;
use state::messaging::media_proxy_utils::{build_media_proxy_url, MediaProxyOptions};
use ui::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn EmbedAudio(src: Str, embed_url: Str, title: Option<Str>, duration: Option<f64>, place: MediaPlace) -> Node {
    let around = use_context(&MESSAGE_MEDIA);
    let name = title.filter(|title| !title.is_empty());
    let name = name.unwrap_or_else(|| derive_default_name_from_message(&place, &embed_url));
    let favorite = use_media_favorite(&place, name.clone(), None, None);
    let (_, shows_download) = media_button_visibility(favorite.can_favorite, &place, MediaKind::Audio);
    let menu = MediaMenu {
        place,
        source_channel: around.channel,
        original_src: src.clone(),
        proxy_url: src.clone(),
        kind: MediaKind::Audio,
        default_name: name.clone(),
        default_alt_text: None,
        natural_width: 0.0,
        natural_height: 0.0,
        hide_reply: false,
    };
    let card = rem_from_px(ATTACHMENT_CARD_WIDTH);
    let frame = style! {
        "display" => "grid",
        "width" => "100%",
        "max-width" => format!("min(100%, {card})"),
        "min-width" => format!("min({card}, 100%)"),
    };
    jsx! {
        <div style={frame} className={styles::container} data-flx="channel.embeds.media.embed-audio.container">
            {None::<Node>}
            <InlineAudioPlayer
                src={build_media_proxy_url(&src, MediaProxyOptions::default())}
                title={name}
                duration={duration}
                favorite={Some(favorite)}
                onDownloadClick={shows_download.then(|| Callback::new(move |e: MouseEvent| {
                    e.prevent_default();
                    e.stop_propagation();
                    download(src.clone(), MediaKind::Audio, None);
                }))}
                onContextMenu={move |e: MouseEvent| open_media_menu(&e, &menu)}
            />
        </div>
    }
}
