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

    register("FavoriteMemes", || favorite_memes().reset());
}
