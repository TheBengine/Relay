// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/media/EmbedAudio.tsx

use crate::place::MediaPlace;
use view::prelude::*;

#[component]
pub fn EmbedAudio(src: Str, embed_url: Str, title: Option<Str>, duration: Option<f64>, place: MediaPlace) -> Node {
    let _ = (src, embed_url, title, duration, place);
    Node::default()
}
