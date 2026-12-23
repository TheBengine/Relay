// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/{ImageUploadFileUtils,AssetUploadHintCopy,AssetFormatCopy,
// AnimatedImageUtils,AnimatedAvifModalUtils}, messaging/utils/FileUtils.ts and voice/utils/MediaCapabilities.ts

use super::file_picker::{read_blob_as_data_url, read_blob_bytes};
use super::image_formats;
use base::rules::assets::Asset;
use base::{time, tr};
use state::app::i18n_display_constants::AVIF_FORMAT_LABEL;
use state::user::locale_utils::get_formatting_locale;
use ui::dialogs::alerts::show_generic_error_modal;
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web::{File, HtmlImageElement};

const UNITS: [&str; 5] = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"];

/// The size in the largest unit that fits, and that unit.
fn in_unit(bytes: f64) -> (f64, &'static str) {
    let (mut value, mut unit) = (bytes.max(0.0), 0);
    while (value * 10.0).round() / 10.0 >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    (value, UNITS[unit])
}

/// "10MB", as the person's language writes it.
pub fn format_file_size(bytes: f64) -> String {
    let (value, unit) = in_unit(bytes);
    let options = format!(r#"{{"style":"unit","unit":"{unit}","unitDisplay":"narrow","maximumFractionDigits":1}}"#);
    time::local_number(value, &get_formatting_locale(), &options)
}

fn mime_of(kind: &str) -> String {
    kind.to_lowercase().split(';').next().unwrap_or_default().trim().to_string()
}

pub fn is_svg_file(file: &File) -> bool {
    matches!(mime_of(&file.type_()).as_str(), "image/svg+xml" | "image/svg") || file.name().to_lowercase().ends_with(".svg")
}

pub fn is_asset_upload_file_allowed(kind: Asset, file: &File) -> bool {
    let name = file.name().to_lowercase();
    let mime = mime_of(&file.type_());
    let named = name.rsplit_once('.').is_some_and(|(_, extension)| kind.allows(extension));
    named || mime.strip_prefix("image/").is_some_and(|mime| kind.policy().upload.contains(&mime.trim_end_matches("+xml")))
}

/// The file as a `data:` address; an SVG always says that it is one.
pub async fn read_image_file_as_upload_data_url(file: &File) -> Result<Str, JsValue> {
    let url = read_blob_as_data_url(file).await?;
    Ok(if is_svg_file(file) {
        format!("data:image/svg+xml;base64,{}", url.split_once(',').map_or("", |(_, data)| data)).into()
    } else {
        url
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inspected {
    pub format: &'static str,
    pub animated: bool,
}

pub async fn inspect_image_file(file: &File) -> Inspected {
    match read_blob_bytes(file).await {
        Ok(bytes) => Inspected { format: image_formats::sniff(&bytes), animated: image_formats::is_animated(&bytes) },
        Err(_) => Inspected { format: "unknown", animated: false },
    }
}

/// Whether the browser can draw it, and so cut it. The source asks by format; here the file itself is tried.
pub async fn can_crop(url: &str) -> bool {
    let Ok(image) = HtmlImageElement::new() else { return false };
    image.set_src(url);
    JsFuture::from(image.decode()).await.is_ok()
}

pub fn unsupported_file_type() -> Str {
    tr!("Unsupported file type.")
}

pub fn show_animated_avif_unsupported_modal() {
    show_generic_error_modal(
        Some(tr!("Animated {avifFormatLabel} not supported", avifFormatLabel = AVIF_FORMAT_LABEL)),
        tr!("This browser can't crop animated {avifFormatLabel} files. Upload a GIF or WebP instead.", avifFormatLabel = AVIF_FORMAT_LABEL),
    );
}

/// `note` is a sentence after it.
pub fn recommended_hint(formats: &str, max_bytes: f64, recommended_size: &str, note: Option<Str>) -> Str {
    let (formats, max_size, size) = (formats.to_string(), format_file_size(max_bytes), recommended_size.to_string());
    match note {
        Some(note) => tr!("{formats}. Max {maxSize}. Recommended: {recommendedSize}. {note}", formats, maxSize = max_size, recommendedSize = size, note),
        None => tr!("{formats}. Max {maxSize}. Recommended: {recommendedSize}", formats, maxSize = max_size, recommendedSize = size),
    }
}

pub fn minimum_hint(formats: &str, max_bytes: f64, minimum_size: &str, aspect_ratio: &str) -> Str {
    tr!(
        "{formats}. Max {maxSize}. Minimum: {minimumSize} ({aspectRatio})",
        formats = formats.to_string(),
        maxSize = format_file_size(max_bytes),
        minimumSize = minimum_size.to_string(),
        aspectRatio = aspect_ratio.to_string()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_take_the_largest_unit_that_fits() {
        assert_eq!(in_unit(0.0), (0.0, "byte"));
        assert_eq!(in_unit(10.0 * 1024.0 * 1024.0), (10.0, "megabyte"));
        assert_eq!(in_unit(1024.0 * 1024.0 - 1.0).1, "megabyte");
    }
}
