// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/ImageCropUtils.ts

use js_sys::Promise;
use shared::expressions::file_picker::read_blob_as_data_url;
use shared::expressions::upload::{can_crop, inspect_image_file, is_svg_file, read_image_file_as_upload_data_url};
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web::{Blob, CanvasRenderingContext2d, File, HtmlCanvasElement, HtmlImageElement, Url};

const SOURCE_MAX_PIXELS: u64 = 32_000_000;
const WEBP_QUALITY_STEPS: [f64; 6] = [0.92, 0.82, 0.72, 0.62, 0.52, 0.42];
const JPEG_QUALITY_STEPS: [f64; 6] = [0.9, 0.8, 0.7, 0.6, 0.5, 0.4];

#[derive(Debug)]
pub enum OptimizeError {
    /// An SVG or moving picture, which is sent as it is.
    SourceTooLarge { bytes: f64 },
    /// Still too large in every form that was tried.
    ProcessedTooLarge { bytes: f64 },
    Failed,
}
impl From<JsValue> for OptimizeError {
    fn from(_: JsValue) -> Self {
        Self::Failed
    }
}

/// Whether the browser can draw the file at all.
pub async fn can_use_file(file: &File) -> bool {
    if is_svg_file(file) {
        return true;
    }
    let Ok(url) = Url::create_object_url_with_blob(file) else { return false };
    let can = can_crop(&url).await;
    let _ = Url::revoke_object_url(&url);
    can
}

/// What is sent to the server: the picture in the middle of a square with sides of `target`, small enough.
pub async fn optimize_image(file: &File, max_bytes: f64, target: u32) -> Result<Str, OptimizeError> {
    let is_svg = is_svg_file(file);
    if is_svg || inspect_image_file(file).await.animated {
        if file.size() > max_bytes {
            return Err(OptimizeError::SourceTooLarge { bytes: file.size() });
        }
        return if is_svg { Ok(read_image_file_as_upload_data_url(file).await?) } else { without_prefix(file).await };
    }
    let url = Url::create_object_url_with_blob(file)?;
    let drawn = draw_in_square(&url, target).await;
    let _ = Url::revoke_object_url(&url);
    let (canvas, context) = drawn?;
    without_prefix(&encode_within(&canvas, &context, max_bytes).await?).await
}

async fn without_prefix(blob: &Blob) -> Result<Str, OptimizeError> {
    let url = read_blob_as_data_url(blob).await?;
    Ok(url.split_once(',').map_or("", |(_, data)| data).to_owned().into())
}

/// Where a picture of this size stands in the square: left, top, width, height.
fn contained(width: f64, height: f64, target: f64) -> [f64; 4] {
    let scale = (target / width).min(target / height);
    let side = |length: f64| (length * scale).round().max(1.0);
    let (width, height) = (side(width), side(height));
    [((target - width) / 2.0).floor(), ((target - height) / 2.0).floor(), width, height]
}

async fn draw_in_square(url: &str, target: u32) -> Result<(HtmlCanvasElement, CanvasRenderingContext2d), OptimizeError> {
    let image = HtmlImageElement::new()?;
    image.set_src(url);
    JsFuture::from(image.decode()).await?;
    let (width, height) = (image.natural_width(), image.natural_height());
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > SOURCE_MAX_PIXELS {
        return Err(OptimizeError::Failed);
    }
    let canvas: HtmlCanvasElement = dom::document().create_element("canvas")?.unchecked_into();
    canvas.set_width(target);
    canvas.set_height(target);
    let context: CanvasRenderingContext2d = canvas.get_context("2d")?.ok_or(OptimizeError::Failed)?.unchecked_into();
    context.set_image_smoothing_enabled(true);
    let _ = js_sys::Reflect::set(&context, &"imageSmoothingQuality".into(), &"high".into());
    let [x, y, to_width, to_height] = contained(width.into(), height.into(), target.into());
    context.draw_image_with_html_image_element_and_dw_and_dh(&image, x, y, to_width, to_height)?;
    Ok((canvas, context))
}

async fn encode_within(canvas: &HtmlCanvasElement, context: &CanvasRenderingContext2d, max_bytes: f64) -> Result<Blob, OptimizeError> {
    let mut attempts = vec![("image/png", None)];
    attempts.extend(WEBP_QUALITY_STEPS.map(|quality| ("image/webp", Some(quality))));
    if !has_transparent_pixels(canvas, context) {
        attempts.extend(JPEG_QUALITY_STEPS.map(|quality| ("image/jpeg", Some(quality))));
    }
    let mut smallest: Option<f64> = None;
    for (mime, quality) in attempts {
        let Some(blob) = encode(canvas, mime, quality).await.filter(|blob| blob.type_().is_empty() || blob.type_() == mime) else { continue };
        if blob.size() <= max_bytes {
            return Ok(blob);
        }
        smallest = Some(smallest.map_or(blob.size(), |bytes| bytes.min(blob.size())));
    }
    Err(smallest.map_or(OptimizeError::Failed, |bytes| OptimizeError::ProcessedTooLarge { bytes }))
}

async fn encode(canvas: &HtmlCanvasElement, mime: &str, quality: Option<f64>) -> Option<Blob> {
    let made = Promise::new(&mut |done, failed| {
        let quality = quality.map_or(JsValue::UNDEFINED, JsValue::from);
        if canvas.to_blob_with_type_and_encoder_options(&done, mime, &quality).is_err() {
            let _ = failed.call0(&JsValue::NULL);
        }
    });
    JsFuture::from(made).await.ok()?.dyn_into().ok()
}

fn has_transparent_pixels(canvas: &HtmlCanvasElement, context: &CanvasRenderingContext2d) -> bool {
    let pixels = context.get_image_data(0.0, 0.0, canvas.width().into(), canvas.height().into());
    pixels.map_or(true, |pixels| pixels.data().chunks(4).any(|pixel| pixel[3] < 255))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_stands_in_the_middle_of_its_square() {
        assert_eq!(contained(256.0, 128.0, 128.0), [0.0, 32.0, 128.0, 64.0]);
        assert_eq!(contained(10.0, 20.0, 128.0), [32.0, 0.0, 64.0, 128.0]);
        assert_eq!(contained(10000.0, 1.0, 128.0), [0.0, 63.0, 128.0, 1.0]);
    }
}
