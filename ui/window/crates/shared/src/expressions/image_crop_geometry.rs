// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ImageCropModal.tsx

//! Where the picture stands under the frame, and which part of it that is.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}
impl Size {
    pub fn times(self, by: f64) -> Size {
        Size { width: self.width * by, height: self.height * by }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// What a person has made of the picture so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    /// The picture as it fits the window, before zooming.
    pub display: Size,
    pub frame: Size,
    pub at: Point,
    pub zoom: f64,
    /// 0, 90, 180 or 270.
    pub rotation: u32,
    pub height_ratio: f64,
}

/// The largest frame of that shape inside the picture.
fn frame_within(size: Size, aspect_ratio: f64) -> Size {
    let height = size.width / aspect_ratio;
    if height > size.height {
        Size { width: size.height * aspect_ratio, height: size.height }
    } else {
        Size { width: size.width, height }
    }
}

fn turned(Point { x, y }: Point, rotation: u32) -> Point {
    match rotation {
        90 => Point { x: y, y: -x },
        180 => Point { x: -x, y: -y },
        270 => Point { x: -y, y: x },
        _ => Point { x, y },
    }
}

impl Crop {
    /// The picture in its window. `None` while one of them has no size.
    pub fn fitted(natural: Size, container: Size, aspect_ratio: f64, height_ratio: f64) -> Option<Crop> {
        if [natural.width, natural.height, container.width, container.height].contains(&0.0) {
            return None;
        }
        let display = natural.times((container.width / natural.width).min(container.height / natural.height));
        let frame = frame_within(display, aspect_ratio / height_ratio);
        Some(Crop { display, frame, at: Point::default(), zoom: 1.0, rotation: 0, height_ratio })
    }

    pub fn shown(&self) -> Size {
        self.display.times(self.zoom)
    }

    /// The same with the picture there, as far as it still fills the frame.
    pub fn moved_to(self, at: Point) -> Crop {
        let (shown, frame) = (self.shown(), self.frame);
        let within = |value: f64, excess: f64| {
            let most = excess.abs() / 2.0;
            value.max(-most).min(most)
        };
        let at = Point { x: within(at.x, shown.width - frame.width), y: within(at.y, shown.height - frame.height) };
        Crop { at, ..self }
    }

    pub fn zoomed(self, zoom: f64) -> Crop {
        Crop { zoom, ..self }.moved_to(self.at)
    }

    pub fn rotated(self) -> Crop {
        Crop { rotation: (self.rotation + 90) % 360, ..self }.moved_to(turned(self.at, 90))
    }

    pub fn has_edits(&self) -> bool {
        self.zoom != 1.0 || self.rotation != 0 || self.at != Point::default() || self.height_ratio != 1.0
    }

    pub fn covers_the_picture(&self) -> bool {
        let shown = self.shown();
        (self.frame.width - shown.width).abs() <= 1.0 && (self.frame.height - shown.height).abs() <= 1.0
    }

    /// How to draw what the frame shows on a canvas of at most `max`.
    pub fn drawing(&self, natural_width: f64, max: Size) -> Drawing {
        let (shown, frame) = (self.shown(), self.frame);
        let scale = natural_width / shown.width;
        let cut = frame.times(scale);
        let fit = (max.width / cut.width).min(max.height / cut.height).min(1.0);
        let whole = |side: f64| (side * fit).floor().max(1.0);
        let canvas = Size { width: whole(cut.width).min(cut.width), height: whole(cut.height).min(cut.height) };
        let at = turned(self.at, self.rotation);
        let on_side = !self.rotation.is_multiple_of(180);
        let swap = |size: Size| if on_side { Size { width: size.height, height: size.width } } else { size };
        let (frame_here, source_size, target_size) = (swap(frame), swap(cut), swap(canvas));
        let source = Point {
            x: ((shown.width - frame_here.width) / 2.0 - at.x) * scale,
            y: ((shown.height - frame_here.height) / 2.0 - at.y) * scale,
        };
        let target = match self.rotation {
            90 => Point { x: 0.0, y: -canvas.width },
            180 => Point { x: -canvas.width, y: -canvas.height },
            270 => Point { x: -canvas.height, y: 0.0 },
            _ => Point::default(),
        };
        let source = Point { x: source.x.max(0.0), y: source.y.max(0.0) };
        Drawing { source, source_size, target, target_size, canvas }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawing {
    pub source: Point,
    pub source_size: Size,
    pub target: Point,
    pub target_size: Size,
    pub canvas: Size,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide() -> Crop {
        // 2000 x 1000 in a window of 400 x 400, cut to a square
        Crop::fitted(Size { width: 2000.0, height: 1000.0 }, Size { width: 400.0, height: 400.0 }, 1.0, 1.0).unwrap()
    }

    #[test]
    fn the_frame_fits_and_the_picture_fills_it() {
        let crop = wide();
        assert_eq!((crop.display.width, crop.display.height, crop.frame.width), (400.0, 200.0, 200.0));
        assert_eq!(crop.moved_to(Point { x: 500.0, y: 30.0 }).at, Point { x: 100.0, y: 0.0 });
        assert!(!crop.has_edits() && !crop.covers_the_picture());
        let zoomed = crop.zoomed(2.0).moved_to(Point { x: -300.0, y: 100.0 });
        assert_eq!(zoomed.zoomed(1.0).at, Point { x: -100.0, y: 0.0 }, "comes back inside when it shrinks");
    }

    #[test]
    fn draws_what_the_frame_shows() {
        let max = Size { width: 1024.0, height: 1024.0 };
        let middle = wide().drawing(2000.0, max);
        assert_eq!((middle.source, middle.source_size.width), (Point { x: 500.0, y: 0.0 }, 1000.0));
        assert_eq!(middle.canvas, Size { width: 1000.0, height: 1000.0 });
        let left = wide().moved_to(Point { x: 100.0, y: 0.0 }).drawing(2000.0, Size { width: 500.0, height: 500.0 });
        assert_eq!((left.source.x, left.canvas.width), (0.0, 500.0));
        let upside_down = wide().rotated().rotated().drawing(2000.0, max);
        assert_eq!((upside_down.target, upside_down.source.x), (Point { x: -1000.0, y: -1000.0 }, 500.0));
    }
}
