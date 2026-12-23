// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/DimensionUtils.ts

use ui_base::theme::rem_from_px;
use view::{style, Str, Style};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediaDimensions {
    pub width: f64,
    pub height: f64,
}

/// `Math.round`
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn fit_media_within_bounds(media: MediaDimensions, bounds: MediaDimensions, least: MediaDimensions) -> MediaDimensions {
    if media == bounds {
        return media;
    }
    let ratio = if media.width > bounds.width { bounds.width / media.width } else { 1.0 };
    let width = round(media.width * ratio).max(least.width);
    let height = round(media.height * ratio).max(least.height);
    let ratio = if height > bounds.height { bounds.height / height } else { 1.0 };
    MediaDimensions { width: round(width * ratio).max(least.width), height: round(height * ratio).max(least.height) }
}

fn safe(media: MediaDimensions) -> MediaDimensions {
    let safe = |value: f64| if value.is_finite() && value > 0.0 { value } else { 1.0 };
    MediaDimensions { width: safe(media.width), height: safe(media.height) }
}

pub fn aspect_ratio(media: MediaDimensions) -> Str {
    (media.width / media.height).to_string().into()
}

/// `createCalculator({maxWidth, maxHeight, responsive: true}).calculate(media, {aspectRatio: true})`:
/// the size it is shown in, and the style for that.
pub fn contain_media(media: MediaDimensions, max_width: f64, max_height: f64, responsive: bool) -> (MediaDimensions, Style) {
    let bounds = MediaDimensions { width: max_width, height: max_height };
    let fitted = fit_media_within_bounds(safe(media), bounds, MediaDimensions { width: 0.0, height: 0.0 });
    let widest = Str::from(format!("min(100%, {})", rem_from_px(fitted.width)));
    let style = style! {
        "max-width" => widest.clone(),
        "max-height" => rem_from_px(fitted.height),
        "width" => if responsive { "100%".into() } else { widest },
        "display" => "block",
        "aspect-ratio" => aspect_ratio(fitted),
    };
    (fitted, style)
}

/// The same with `preserve: true`: the size stays as it is.
pub fn preserve_media(media: MediaDimensions) -> (MediaDimensions, Style) {
    let media = safe(media);
    let style = style! { "width" => rem_from_px(media.width), "max-width" => "100%", "aspect-ratio" => aspect_ratio(media) };
    (media, style)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_as_the_source_does() {
        let fit = |width, height| {
            let zero = MediaDimensions { width: 0.0, height: 0.0 };
            let size = fit_media_within_bounds(MediaDimensions { width, height }, MediaDimensions { width: 550.0, height: 350.0 }, zero);
            (size.width, size.height)
        };
        assert_eq!(fit(640.0, 400.0), (550.0, 344.0));
        assert_eq!(fit(100.0, 1000.0), (35.0, 350.0));
        assert_eq!(fit(20.0, 20.0), (20.0, 20.0));
        assert_eq!(fit(3000.0, 1.0), (550.0, 0.0));
    }
}
