// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/constants/AvatarStatusGeometry.ts

/// Where the status stands on an avatar, in the avatar's own pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct StatusGeometry {
    pub size: f64,
    pub cx: f64,
    pub cy: f64,
    pub radius: f64,
    pub border_width: f64,
    /// Width and height of the phone sign.
    pub phone: Option<(f64, f64)>,
}

/// The sizes that have masks of their own in `SVGMasks`.
pub const AVATAR_SIZES: [f64; 11] = [16.0, 20.0, 24.0, 32.0, 36.0, 40.0, 44.0, 48.0, 56.0, 80.0, 120.0];

type Row = (f64, StatusGeometry);

const fn dot(avatar: f64, size: f64, center: f64, radius: f64, border_width: f64) -> Row {
    (avatar, StatusGeometry { size, cx: center, cy: center, radius, border_width, phone: None })
}
const fn phone(of: Row, cy: f64, height: f64) -> Row {
    (of.0, StatusGeometry { cy, phone: Some((of.1.size, height)), ..of.1 })
}

const STATUS_GEOMETRY: [Row; 11] = [
    dot(16.0, 10.0, 13.0, 5.0, 0.0),
    dot(20.0, 10.0, 17.0, 6.0, 1.0),
    dot(24.0, 10.0, 20.0, 7.0, 2.0),
    dot(32.0, 10.0, 27.0, 8.0, 3.0),
    dot(36.0, 10.0, 30.0, 8.0, 3.0),
    dot(40.0, 12.0, 34.0, 9.0, 3.0),
    dot(44.0, 14.0, 38.0, 10.0, 3.0),
    dot(48.0, 14.0, 42.0, 10.0, 3.0),
    dot(56.0, 16.0, 49.0, 11.0, 3.0),
    dot(80.0, 16.0, 68.0, 11.2, 3.2),
    dot(120.0, 24.0, 100.0, 16.8, 4.8),
];

const STATUS_GEOMETRY_MOBILE: [Row; 11] = [
    phone(STATUS_GEOMETRY[0], 10.0, 16.0),
    phone(STATUS_GEOMETRY[1], 14.0, 16.0),
    phone(STATUS_GEOMETRY[2], 17.0, 16.0),
    phone(STATUS_GEOMETRY[3], 24.0, 16.0),
    phone(STATUS_GEOMETRY[4], 27.0, 16.0),
    phone(STATUS_GEOMETRY[5], 31.0, 18.0),
    phone(STATUS_GEOMETRY[6], 35.0, 20.0),
    phone(STATUS_GEOMETRY[7], 39.0, 20.0),
    phone(STATUS_GEOMETRY[8], 45.0, 24.0),
    phone(STATUS_GEOMETRY[9], 64.0, 24.0),
    phone(STATUS_GEOMETRY[10], 95.0, 34.0),
];

pub fn status_geometry(avatar_size: f64, is_mobile: bool) -> StatusGeometry {
    let rows = if is_mobile { &STATUS_GEOMETRY_MOBILE } else { &STATUS_GEOMETRY };
    let [first, .., last] = rows;
    if avatar_size <= first.0 {
        return scale(first.1, avatar_size / first.0);
    }
    for pair in rows.windows(2) {
        if let [lower, upper] = pair {
            if avatar_size < upper.0 {
                return between(lower.1, upper.1, (avatar_size - lower.0) / (upper.0 - lower.0));
            }
        }
    }
    scale(last.1, avatar_size / last.0)
}

fn between(from: StatusGeometry, to: StatusGeometry, progress: f64) -> StatusGeometry {
    let mix = |from: f64, to: f64| from + (to - from) * progress;
    StatusGeometry {
        size: mix(from.size, to.size),
        cx: mix(from.cx, to.cx),
        cy: mix(from.cy, to.cy),
        radius: mix(from.radius, to.radius),
        border_width: mix(from.border_width, to.border_width),
        phone: from.phone.zip(to.phone).map(|(from, to)| (mix(from.0, to.0), mix(from.1, to.1))),
    }
}

fn scale(of: StatusGeometry, scale: f64) -> StatusGeometry {
    StatusGeometry {
        size: of.size * scale,
        cx: of.cx * scale,
        cy: of.cy * scale,
        radius: of.radius * scale,
        border_width: of.border_width * scale,
        phone: of.phone.map(|(width, height)| (width * scale, height * scale)),
    }
}
