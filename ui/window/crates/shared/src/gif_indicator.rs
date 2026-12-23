// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/media/GifIndicator.tsx

use view::prelude::*;

#[component]
pub fn GifIndicator() -> Node {
    jsx! {
        <div className={css::GifIndicator::indicator} aria-hidden="true" data-flx="channel.embeds.media.gif-indicator.indicator">"GIF"</div>
    }
}
