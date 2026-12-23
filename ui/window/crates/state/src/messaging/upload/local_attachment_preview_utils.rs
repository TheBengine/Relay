// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/LocalAttachmentPreviewUtils.ts

//! With EmbeddableImageTypes.ts.

use super::local_file::LocalFile;

const LOCAL_MEDIA_PREVIEW_MAX_BYTES: f64 = 10.0 * 1024.0 * 1024.0;
const LOCAL_VIDEO_THUMBNAIL_MAX_EDGE: f64 = 640.0;

pub fn is_embeddable_image_file(file: &LocalFile) -> bool {
    let kind = file.kind.to_lowercase();
    let kind = kind.split(';').next().unwrap_or_default().trim();
    let extension = file.name.rsplit('.').next().unwrap_or_default().to_lowercase();
    matches!(kind, "image/jpeg" | "image/png" | "image/gif" | "image/webp" | "image/avif" | "image/svg+xml" | "image/svg")
        || matches!(&*extension, "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "svg")
}

fn can_eagerly_preview_local_media(file: &LocalFile) -> bool {
    file.size <= LOCAL_MEDIA_PREVIEW_MAX_BYTES
}

pub fn should_eagerly_preview_local_image(file: &LocalFile) -> bool {
    is_embeddable_image_file(file) && can_eagerly_preview_local_media(file)
}

pub fn should_eagerly_preview_local_video(file: &LocalFile) -> bool {
    file.kind.to_lowercase().starts_with("video/") && can_eagerly_preview_local_media(file)
}

/// Width and height with the longest edge at most 640; 0 when one of them is unknown.
pub fn get_scaled_media_dimensions(width: f64, height: f64) -> (f64, f64) {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return (0.0, 0.0);
    }
    let largest = width.max(height);
    if largest <= LOCAL_VIDEO_THUMBNAIL_MAX_EDGE {
        return (width, height);
    }
    let scale = |edge: f64| (edge * (LOCAL_VIDEO_THUMBNAIL_MAX_EDGE / largest)).round().max(1.0);
    (scale(width), scale(height))
}

pub fn has_renderable_local_preview(file: &LocalFile, preview_url: Option<&str>, thumbnail_url: Option<&str>) -> bool {
    if file.kind.starts_with("video/") {
        return thumbnail_url.is_some();
    }
    is_embeddable_image_file(file) && preview_url.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews() {
        let file = |name: &'static str, kind: &'static str| LocalFile { name: name.into(), kind: kind.into(), ..Default::default() };
        assert!(is_embeddable_image_file(&file("a.PNG", "")) && is_embeddable_image_file(&file("a", "Image/webp; x")));
        assert!(!is_embeddable_image_file(&file("a.txt", "text/plain")));
        assert_eq!(get_scaled_media_dimensions(1920.0, 1080.0), (640.0, 360.0));
        assert_eq!(get_scaled_media_dimensions(9000.0, 2.0), (640.0, 1.0));
        assert_eq!((get_scaled_media_dimensions(100.0, 50.0), get_scaled_media_dimensions(0.0, 50.0)), ((100.0, 50.0), (0.0, 0.0)));
    }
}
