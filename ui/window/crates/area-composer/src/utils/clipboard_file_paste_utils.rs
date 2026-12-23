// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ClipboardFilePasteUtils.ts

use state::messaging::upload::LocalFile;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = "
const extensions = new Map([
	['image/png', '.png'], ['image/jpeg', '.jpg'], ['image/jpg', '.jpg'], ['image/gif', '.gif'],
	['image/webp', '.webp'], ['image/avif', '.avif'], ['image/svg+xml', '.svg'],
]);
const imageFile = (blob, index, preferred) => {
	if (blob instanceof File && blob.name) return blob;
	const type = blob.type || preferred || 'application/octet-stream';
	const extension = extensions.get(type.toLowerCase()) ?? '';
	return new File([blob], `clipboard-image-${index + 1}${extension}`, {type, lastModified: Date.now()});
};
export const usable_files = (data) =>
	Array.from(data.files ?? []).filter((file) => file.size > 0 || file.type.length > 0 || file.name.length > 0);
export const read_image_files = async () => {
	const files = [];
	try {
		for (const item of await navigator.clipboard.read()) {
			for (const type of item.types.filter((type) => type.toLowerCase().startsWith('image/'))) {
				try {
					const blob = await item.getType(type);
					if (blob.size > 0) files.push(imageFile(blob, files.length, type));
				} catch {}
			}
		}
	} catch {}
	return files;
};
")]
extern "C" {
    fn usable_files(data: &web_sys::DataTransfer) -> Vec<web_sys::File>;
    async fn read_image_files() -> JsValue;
}

pub fn get_clipboard_data_files(data: &web_sys::DataTransfer) -> Vec<LocalFile> {
    usable_files(data).into_iter().map(LocalFile::new).collect()
}

/// Pictures that the browser only gives when asked for them; none when it may not.
pub async fn read_clipboard_image_files() -> Vec<LocalFile> {
    let files: js_sys::Array = read_image_files().await.unchecked_into();
    files.iter().filter_map(|file| file.dyn_into().ok()).map(LocalFile::new).collect()
}
