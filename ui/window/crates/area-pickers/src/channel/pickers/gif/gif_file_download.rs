// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/GifFileDownload.ts

use state::expressions::gif_commands::Gif;
use view::js_sys::Array;
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web::{Blob, File, FilePropertyBag, Response};

const DOWNLOAD_CANDIDATES_MAX: usize = 8;

fn file_name(gif: &Gif) -> String {
    let base = [&gif.id, &gif.slug].into_iter().find(|name| !name.is_empty()).map_or("gif", |name| name.as_str());
    let mut name = String::new();
    for char in base.to_lowercase().chars() {
        match char {
            'a'..='z' | '0'..='9' | '_' | '-' => name.push(char),
            _ if name.ends_with('-') => {}
            _ => name.push('-'),
        }
    }
    name.truncate(64);
    name + ".gif"
}

fn image_addresses(gif: &Gif) -> Vec<Str> {
    let formats = ["gif", "tinygif", "nanogif"].iter().filter_map(|key| gif.media.get(*key));
    let is_gif = |url: &&Str| url.split('?').next().is_some_and(|path| path.to_lowercase().ends_with(".gif"));
    let own = [&gif.proxy_src, &gif.src].into_iter().filter(is_gif).cloned();
    let mut all: Vec<Str> = Vec::new();
    for url in formats.flat_map(|format| [format.proxy_src.clone(), format.src.clone()]).chain(own) {
        if !url.is_empty() && !all.contains(&url) {
            all.push(url);
        }
    }
    all.truncate(DOWNLOAD_CANDIDATES_MAX);
    all
}

async fn fetch(url: &str) -> Result<Blob, JsValue> {
    let response: Response = JsFuture::from(dom::window().fetch_with_str(url)).await?.dyn_into()?;
    if !response.ok() {
        return Err(response.status().into());
    }
    JsFuture::from(response.blob()?).await?.dyn_into()
}

/// `None`: none of its addresses gave a picture.
pub async fn download_gif_as_image_file(gif: &Gif) -> Option<File> {
    let options = FilePropertyBag::new();
    options.set_type("image/gif");
    for url in image_addresses(gif) {
        if let Some(blob) = fetch(&url).await.ok().filter(|blob| blob.size() > 0.0) {
            return File::new_with_blob_sequence_and_options(&Array::of1(&blob), &file_name(gif), &options).ok();
        }
    }
    None
}
