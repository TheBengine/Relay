// SPDX-License-Identifier: AGPL-3.0-or-later
// From copyMediaToClipboard and copyMediaLinkToClipboard in
// fluxer_app/src/features/ui/action_menu/items/MediaMenuData.tsx, without Electron's way to copy files

use crate::messaging::file_download_utils::is_relay_media_url;
use crate::messaging::media_viewer_item_utils::MediaKind;
use base::{tr, Str};
use state::messaging::media_proxy_utils::{build_media_proxy_url, strip_media_proxy_params, MediaProxyOptions};
use ui::commands::toast_commands::{create_toast, destroy_toast, success};
use ui::commands::text_copy_commands;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::state::toast::{ToastProps, ToastType};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = r#"
async function convertImageBlobToPng(blob) {
	if (blob.type === 'image/png') return blob;
	if (blob.size === 0) throw new Error('Image blob is empty');
	let bitmap;
	try {
		bitmap = await createImageBitmap(blob, {imageOrientation: 'from-image'});
	} catch {
		bitmap = await createImageBitmap(blob);
	}
	try {
		const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
		const context = canvas.getContext('2d');
		if (!context) throw new Error('OffscreenCanvas 2D context is unavailable');
		context.drawImage(bitmap, 0, 0);
		return await canvas.convertToBlob({type: 'image/png'});
	} finally {
		bitmap.close();
	}
}
async function fetchFirstPngBlob(urls) {
	let lastError = null;
	for (const url of urls) {
		try {
			const response = await fetch(url);
			if (!response.ok) throw new Error(`Unexpected response status ${response.status} for ${url}`);
			return await convertImageBlobToPng(await response.blob());
		} catch (error) {
			lastError = error;
		}
	}
	throw lastError ?? new Error('Failed to fetch and convert image');
}
export async function write_image(urls) {
	if (!navigator.clipboard?.write || typeof ClipboardItem === 'undefined') {
		throw new Error('Clipboard image write is unavailable');
	}
	await navigator.clipboard.write([new ClipboardItem({'image/png': fetchFirstPngBlob(urls)})]);
}
"#)]
extern "C" {
    /// The first of the addresses that can be read; asked for before the pictures are there, as the browser wants it.
    #[wasm_bindgen(catch)]
    async fn write_image(urls: Vec<String>) -> Result<(), JsValue>;
}

pub fn show_media_expired() {
    show_generic_error_modal(None, tr!("Attachment has expired or is unavailable"));
}

async fn copy_address(src: &str, told: Str) {
    text_copy_commands::copy(src, true).await;
    success(told);
}

pub async fn copy_media_link_to_clipboard(src: Str) {
    if src.is_empty() {
        return show_media_expired();
    }
    copy_address(&src, tr!("Link copied to clipboard")).await;
}

/// A picture itself; of everything else its address.
pub async fn copy_media_to_clipboard(src: Str, proxy_url: Str, kind: MediaKind) {
    if src.is_empty() {
        return show_media_expired();
    }
    match kind {
        MediaKind::File => return copy_address(&src, tr!("Link copied to clipboard")).await,
        MediaKind::Image => {}
        _ => return copy_address(&src, tr!("URL copied to clipboard")).await,
    }
    let mut urls = Vec::new();
    if !proxy_url.is_empty() {
        let base = strip_media_proxy_params(&proxy_url);
        let png = MediaProxyOptions { format: Some("png"), ..Default::default() };
        urls.extend([build_media_proxy_url(&base, png).to_string(), base.to_string()]);
    }
    urls.push(src.to_string());
    let waiting = create_toast(ToastProps { timeout: Some(0), ..ToastProps::new(ToastType::Info, tr!("Copying image...")) });
    let copied = write_image(urls).await;
    destroy_toast(&waiting);
    let Err(error) = copied else {
        success(tr!("Image copied to clipboard"));
        return;
    };
    web_sys::console::error_2(&"Failed to copy image to clipboard:".into(), &error);
    if is_relay_media_url(&src) {
        show_generic_error_modal(None, tr!("Failed to copy to clipboard"));
    } else {
        copy_address(&src, tr!("URL copied to clipboard")).await;
    }
}
