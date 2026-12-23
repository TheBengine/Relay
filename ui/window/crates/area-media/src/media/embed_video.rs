// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/media/EmbedVideo.tsx

use crate::place::MediaPlace;
use ui::utils::dimension_utils::MediaDimensions;
use view::prelude::*;

#[component]
pub fn EmbedVideo(
    src: Str,
    embed_url: Str,
    natural: Option<MediaDimensions>,
    bounds: Option<MediaDimensions>,
    placeholder: Option<Str>,
    title: Option<Str>,
    alt: Option<Str>,
    duration: Option<f64>,
    place: MediaPlace,
    fill_container: bool,
) -> Node {
    let _ = (src, embed_url, natural, bounds, placeholder, title, alt, duration, place, fill_container);
    Node::default()
}
