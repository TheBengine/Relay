// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MediaDimensionConfig.ts and MediaProxyRequestSize.ts

use base::numbers::fixed;
use state::messaging::media_proxy_utils::snap_media_proxy_image_size;
use ui::utils::dimension_utils::{fit_media_within_bounds, MediaDimensions};

const fn size(width: f64, height: f64) -> MediaDimensions {
    MediaDimensions { width, height }
}

/// Also of a mosaic of several.
pub const ATTACHMENT_DIMENSIONS: MediaDimensions = size(550.0, 350.0);
pub const EMBED_DIMENSIONS: MediaDimensions = size(400.0, 300.0);
pub const EMBED_TALL_DIMENSIONS: MediaDimensions = size(400.0, 450.0);
const MIN_USEFUL_MEDIA_SIZE: f64 = 40.0;

pub fn is_useful_visual_media_size(natural: MediaDimensions, bounds: MediaDimensions) -> bool {
    if !(natural.width > 0.0 && natural.height > 0.0) {
        return false;
    }
    let fitted = fit_media_within_bounds(natural, bounds, size(0.0, 0.0));
    fitted.width >= MIN_USEFUL_MEDIA_SIZE && fitted.height >= MIN_USEFUL_MEDIA_SIZE
}

/// JavaScript's `Math.round`.
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Which size to ask the server for; nothing when the picture is to come as it is.
pub fn resolve_proxy_request_size(layout: MediaDimensions, source: MediaDimensions) -> Option<MediaDimensions> {
    if !(source.width > 0.0 && source.height > 0.0 && layout.width > 0.0 && layout.height > 0.0) {
        return None;
    }
    let longest = layout.width.max(layout.height);
    let snapped = f64::from(snap_media_proxy_image_size(longest, true));
    if snapped >= source.width.max(source.height) {
        return None;
    }
    let scale = snapped / longest;
    let asked = size(
        source.width.min(round(layout.width * scale).max(1.0)),
        source.height.min(round(layout.height * scale).max(1.0)),
    );
    (asked != source).then_some(asked)
}

const FILE_SIZE_UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];

/// `formatFileSize` of messaging/utils/FileUtils.ts
pub fn format_file_size(bytes: f64) -> String {
    let mut value = bytes.max(0.0);
    let mut unit = 0;
    while value >= 1024.0 && unit < FILE_SIZE_UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if round(value * 10.0) / 10.0 >= 1024.0 && unit < FILE_SIZE_UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{}{}", fixed(value, 0, 1), FILE_SIZE_UNITS.get(unit).copied().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_of_files_read_as_in_the_source() {
        let sizes = [0.0, 1023.0, 1024.0, 1290.0, 1048575.0, 5.0 * 1024.0 * 1024.0];
        assert_eq!(sizes.map(format_file_size), ["0B", "1,023B", "1kB", "1.3kB", "1MB", "5MB"]);
    }

    #[test]
    fn asks_for_no_more_than_is_there() {
        assert_eq!(resolve_proxy_request_size(size(400.0, 200.0), size(420.0, 210.0)), None);
        let asked = resolve_proxy_request_size(size(350.0, 350.0), size(4000.0, 4000.0));
        assert!(asked.is_some_and(|asked| asked.width == asked.height && asked.width >= 350.0));
    }
}
