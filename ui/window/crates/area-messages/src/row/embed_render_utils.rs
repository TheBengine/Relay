// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/EmbedRenderUtils.ts

//! Only what a message's own text needs; the area for media ports the rest.

use base::wire::Embed;
use markdown_ast::Node;
use state::{user_settings, Message};

fn has_rich_embed_content(embed: &Embed) -> bool {
    embed.title.value().is_some()
        || embed.description.value().is_some_and(|text| !text.is_empty())
        || embed.author.value().is_some()
        || embed.footer.value().is_some()
        || embed.fields.value().is_some_and(|fields| !fields.is_empty())
        || (embed.provider.value().is_some() && embed.r#type != "gifv")
}

pub fn is_media_only_embed(embed: &Embed) -> bool {
    !has_rich_embed_content(embed)
        && (embed.image.value().is_some()
            || embed.thumbnail.value().is_some()
            || embed.video.value().is_some()
            || embed.audio.value().is_some())
}

/// `shouldHideContent`: the text is only the link of the picture that is shown below it.
pub fn should_hide_content(message: &Message, nodes: &[Node]) -> bool {
    user_settings().render_embeds()
        && !message.embeds.is_empty()
        && message.embeds.iter().all(is_media_only_embed)
        && matches!(nodes, [Node::Link { .. }])
        && !message.suppress_embeds()
}
