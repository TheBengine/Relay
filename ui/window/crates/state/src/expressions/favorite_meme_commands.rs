// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/commands/FavoriteMemeCommands.tsx

use crate::app::endpoints;
use crate::channel::shared_work::LogError;
use crate::expressions::favorite_gif_types::GifMedia;
use crate::expressions::favorite_meme::FavoriteMeme;
use crate::slots::{ErrorDialog, Toast, ERROR_DIALOG, TOAST};
use crate::{favorite_memes, users};
use base::constants::api_error_codes::api_error_codes;
use base::constants::app_constants::ME;
use base::constants::limit_constants::MAX_FAVORITE_MEMES_PREMIUM;
use base::wire::Field;
use base::{tr, Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::Serialize;

static LOGGER: Logger = Logger::new("FavoriteMemes");

#[derive(Clone, Debug, Default, Serialize)]
pub struct FavoriteMemeFromMessage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachment_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embed_index: Option<usize>,
    pub name: Str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alt_text: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Str>>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct FavoriteMemeFromUrl {
    pub url: Str,
    pub name: Str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alt_text: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gif_slug: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gif_provider: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media: Option<GifMedia>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct FavoriteMemeUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<Str>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub alt_text: Field<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Str>>,
}

fn success_toast(text: Str) {
    TOAST.call(Toast { kind: "success", text });
}

/// `MaxFavoriteMemesModal`, as it is on a server of one's own.
fn show_max_favorite_memes_modal() {
    let user = rx::untracked(|| users().current_user());
    let count = user.map_or(MAX_FAVORITE_MEMES_PREMIUM as f64, |user| user.max_favorite_memes());
    ERROR_DIALOG.call(ErrorDialog {
        title: tr!("You're at the saved media limit"),
        message: tr!(
            "You have {count, plural, one {# saved media item} other {# saved media items}}, the most your instance admin allows.",
            count = count
        ),
    });
}

/// Too many is said in a window of its own and is then no error any more.
fn created(result: Result<(), Error>) -> Result<(), Error> {
    match result {
        Ok(()) => success_toast(tr!("Added to saved media")),
        Err(error) if error.has_code(api_error_codes::MAX_FAVORITE_MEMES) => show_max_favorite_memes_modal(),
        Err(error) => return Err(error),
    }
    Ok(())
}

pub async fn create_favorite_meme(
    channel_id: Id,
    message_id: Id,
    params: &FavoriteMemeFromMessage,
) -> Result<(), Error> {
    let request = http::post(endpoints::channel_message_favorite_memes(channel_id, message_id)).json(params);
    created(request.done().await.or_log(LOGGER, format!("Failed to add favorite meme from message {message_id}")))
}

pub async fn create_favorite_meme_from_url(params: &FavoriteMemeFromUrl) -> Result<(), Error> {
    let request = http::post(endpoints::user_favorite_memes(ME)).json(params);
    created(request.done().await.or_log(LOGGER, format!("Failed to add favorite meme from URL {}", params.url)))
}

pub async fn update_favorite_meme(meme_id: Id, params: &FavoriteMemeUpdate) -> Result<(), Error> {
    let request = http::patch(endpoints::user_favorite_meme(ME, meme_id)).json(params);
    let meme: FavoriteMeme =
        request.send().await.or_log(LOGGER, format!("Failed to update favorite meme {meme_id}"))?;
    favorite_memes().update_meme(&meme);
    success_toast(tr!("Updated saved media"));
    Ok(())
}

pub async fn delete_favorite_meme(meme_id: Id) -> Result<(), Error> {
    let request = http::delete(endpoints::user_favorite_meme(ME, meme_id));
    request.done().await.or_log(LOGGER, format!("Failed to delete favorite meme {meme_id}"))?;
    favorite_memes().delete_meme(meme_id);
    success_toast(tr!("Removed from saved media"));
    Ok(())
}
