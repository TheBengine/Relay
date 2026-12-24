// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ImageRetention.ts

use super::lru::Lru;
use std::cell::RefCell;
use view::prelude::*;
use view::web::{Document, HtmlImageElement, Url};

const RETAINED_IMAGE_BYTE_BUDGET: u64 = 192 * 1024 * 1024;
const RETAINED_IMAGE_MAX_ENTRIES: usize = 2000;
const RETAINED_VECTOR_IMAGE_MAX_ENTRIES: usize = 48;
const RETAINED_IMAGE_MAX_PIXELS: u64 = 2048 * 2048;
const RETAINED_IMAGE_MIN_BYTES: u64 = 1024;
const BYTES_PER_PIXEL: u64 = 4;
const MAX_RETAINED_SOURCE_LENGTH: usize = 16 * 1024;

thread_local! {
    /// Pictures that no page shows any more stay decoded while they are held here.
    static RETAINED: RefCell<Lru<HtmlImageElement>> =
        RefCell::new(Lru::new(RETAINED_IMAGE_MAX_ENTRIES, RETAINED_IMAGE_BYTE_BUDGET));
    static RETAINED_VECTORS: RefCell<Lru<HtmlImageElement>> =
        RefCell::new(Lru::new(RETAINED_VECTOR_IMAGE_MAX_ENTRIES, u64::MAX));
}

#[derive(PartialEq)]
enum Kind {
    Raster,
    Vector,
}

fn classify(src: &str) -> Option<Kind> {
    if src.is_empty() || base::text::utf16_len(src) > MAX_RETAINED_SOURCE_LENGTH {
        return None;
    }
    if src.starts_with("data:") || src.starts_with("blob:") {
        return None;
    }
    let url = Url::new(&unwrap_desktop_local_resource_url(src)).ok()?;
    let params = url.search_params();
    if params.get("animated").as_deref() == Some("true") {
        return None;
    }
    let path = url.pathname().to_lowercase();
    if path.ends_with(".gif") && !params.has("format") {
        return None;
    }
    Some(if path.ends_with(".svg") { Kind::Vector } else { Kind::Raster })
}

/// From `DesktopLocalResourceTarget.ts`: the desktop app fetches pictures through itself.
pub fn unwrap_desktop_local_resource_url(value: &str) -> String {
    let inner = || {
        let url = Url::new(value).ok()?;
        let path = url.pathname();
        let through = url.protocol() == "fluxer-app:"
            && url.hostname() == "app"
            && (path == "/proxy" || path.strip_prefix("/proxy/").is_some_and(has_runtime_key));
        through.then(|| url.search_params().get("url")).flatten()
    };
    inner().unwrap_or_else(|| value.to_owned())
}
fn has_runtime_key(path: &str) -> bool {
    let key = path.split('/').next().unwrap_or_default();
    base::text::decode_uri_component(key).is_some_and(|key| !key.trim().is_empty())
}

fn retain(kept: &'static std::thread::LocalKey<RefCell<Lru<HtmlImageElement>>>, src: String, size: u64) {
    if kept.with(|kept| kept.borrow_mut().get(&src).is_some()) {
        return;
    }
    let Ok(holder) = HtmlImageElement::new() else { return };
    holder.set_decoding("async");
    holder.set_src(&src);
    let gone = kept.with(|kept| kept.borrow_mut().insert(src.into(), holder, size));
    drop(gone);
}

pub fn retain_image(image: &HtmlImageElement) {
    if !image.complete() || image.natural_width() == 0 {
        return;
    }
    let src = Some(image.current_src()).filter(|src| !src.is_empty()).unwrap_or_else(|| image.src());
    let pixels = u64::from(image.natural_width()) * u64::from(image.natural_height());
    match classify(&src) {
        Some(Kind::Vector) => retain(&RETAINED_VECTORS, src, 0),
        Some(Kind::Raster) if pixels <= RETAINED_IMAGE_MAX_PIXELS => {
            retain(&RETAINED, src, (pixels * BYTES_PER_PIXEL).max(RETAINED_IMAGE_MIN_BYTES));
        }
        _ => {}
    }
}

/// Holds on to every picture the document loads, until dropped.
pub fn install_image_retention(document: &Document) -> Listener {
    Listener::with(document, "load", Listen::CAPTURE, |event: web::Event| {
        if let Some(image) = event.target().and_then(|target| target.dyn_into::<HtmlImageElement>().ok()) {
            retain_image(&image);
        }
    })
}
