// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/ActiveIframeEmbed.ts

#[derive(Default)]
pub struct ActiveIframeEmbedStore {}

rx::store!(pub fn active_iframe_embed() -> ActiveIframeEmbedStore = ActiveIframeEmbedStore::default(););
