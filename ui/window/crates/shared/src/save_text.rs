// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/DownloadFile.ts `downloadTextFile`

use state::slots::{SaveFile, SAVE_FILE};
use view::web::{Blob, BlobPropertyBag, Url};

/// Long enough to be read by whoever saves it.
const ADDRESS_LIFETIME_MS: i32 = 60_000;

/// Relay asks where to save it.
pub fn save_text_file(text: &str, name: String, mime_type: &str) {
    let options = BlobPropertyBag::new();
    options.set_type(mime_type);
    let blob = Blob::new_with_str_sequence_and_options(&js_sys::Array::of1(&text.into()), &options);
    let Some(src) = blob.ok().and_then(|blob| Url::create_object_url_with_blob(&blob).ok()) else { return };
    SAVE_FILE.call(SaveFile { src: src.clone().into(), name: name.into() });
    view::set_timeout(ADDRESS_LIFETIME_MS, move || {
        let _ = Url::revoke_object_url(&src);
    });
}
