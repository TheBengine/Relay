// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::app::resettable_states::register;
use crate::*;

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    emoji::emoji::start();
    emoji::emoji_picker::start();
    emoji::emoji_sticker_layout::start();
    emoji::expression_picker::start();
    emoji::memes_picker::start();
    emoji::sticker_picker::start();

    expressions::favorite_gif::start();
    search::url_template_providers::start();
    expressions::favorite_gif_import::start();

    register("ExpressionMetadata", || expression_metadata().reset());
    register("ExpressionSource", || expression_source().reset());
    register("FavoriteMemes", || favorite_memes().reset());
}
