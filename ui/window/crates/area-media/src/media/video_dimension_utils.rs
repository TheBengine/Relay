// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/media/VideoDimensionUtils.ts

use ui::utils::dimension_utils::MediaDimensions;

const MIN_RENDER_HEIGHT: f64 = 112.0;
const MAX_LAYOUT_EDGE: f64 = 400.0;
const MAX_INLINE_LONG_EDGE: f64 = 6016.0;
const MAX_INLINE_SHORT_EDGE: f64 = 3384.0;

pub fn normalize(size: Option<MediaDimensions>) -> Option<MediaDimensions> {
    let is_length = |length: f64| length.is_finite() && length > 0.0;
    size.filter(|size| is_length(size.width) && is_length(size.height))
        .map(|size| MediaDimensions { width: size.width.round(), height: size.height.round() })
}

/// Larger ones are shown as files.
pub fn is_inline_playable_video_size(size: Option<MediaDimensions>) -> bool {
    normalize(size).is_none_or(|MediaDimensions { width, height }| {
        width.max(height) <= MAX_INLINE_LONG_EDGE && width.min(height) <= MAX_INLINE_SHORT_EDGE
    })
}

/// How large the player is; a very flat video stands in black.
pub fn resolve_video_layout(size: Option<MediaDimensions>, bounds: Option<MediaDimensions>) -> MediaDimensions {
    let size = normalize(size).unwrap_or(MediaDimensions { width: 16.0, height: 9.0 });
    let bound = |length: Option<f64>| length.filter(|length| length.is_finite() && *length > 0.0).unwrap_or(MAX_LAYOUT_EDGE);
    let max_width = bound(bounds.map(|bounds| bounds.width)).min(MAX_LAYOUT_EDGE);
    let max_height = bound(bounds.map(|bounds| bounds.height));
    let scale = (max_width / size.width).min(max_height / size.height).min(1.0);
    MediaDimensions {
        width: (size.width * scale).round().max(1.0),
        height: (size.height * scale).round().max(MIN_RENDER_HEIGHT),
    }
}

pub fn has_different_aspect_ratio(a: MediaDimensions, b: MediaDimensions, tolerance: f64) -> bool {
    let (a, b) = (a.width / a.height, b.width / b.height);
    a.is_finite() && b.is_finite() && (a - b).abs() / a > tolerance
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn videos_fit() {
        let size = |width, height| Some(MediaDimensions { width, height });
        assert_eq!(resolve_video_layout(size(1280.0, 720.0), None), size(400.0, 225.0).unwrap());
        assert_eq!(resolve_video_layout(size(2000.0, 100.0), size(550.0, 550.0)), size(400.0, 112.0).unwrap());
        assert_eq!(resolve_video_layout(None, None), size(16.0, 112.0).unwrap());
        assert!(!is_inline_playable_video_size(size(7000.0, 100.0)));
        assert!(!is_inline_playable_video_size(size(4000.0, 4000.0)));
    }
}
