// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/SVGMasks.tsx, worked out as in fluxer_app/scripts/GenerateAvatarMasks.ts

use super::avatar_status_layout::round;
use crate::constants::avatar_status_geometry::{status_geometry, StatusGeometry, AVATAR_SIZES};
use crate::constants::typing_constants::{TYPING_BRIDGE_RIGHT_SHIFT_RATIO, TYPING_WIDTH_MULTIPLIER};
use view::prelude::*;

/// Everything an avatar and its status are cut out with, by name; stands once in the page.
#[component]
pub fn SVGMasks() -> Node {
    let sized = AVATAR_SIZES.iter().flat_map(|size| masks_of(*size));
    let masks: Vec<Node> = sized.chain(masks_of_any_size()).collect();
    jsx! {
        <svg
            viewBox="0 0 1 1"
            aria-hidden={true}
            style={style! {
                "position" => "absolute", "pointer-events" => "none", "top" => "-1px", "left" => "-1px",
                "width" => px(1), "height" => px(1),
            }}
        >
            <defs>{masks}</defs>
        </svg>
    }
}

const WHITE: &str = "white";
const BLACK: &str = "black";

fn mask(id: String, shapes: Vec<Node>) -> Node {
    jsx! { <mask id={id} maskContentUnits="objectBoundingBox" viewBox="0 0 1 1">{shapes}</mask> }
}

/// `Number(value.toFixed(6)).toString()`
fn short(value: f64) -> String {
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}
fn four(value: f64) -> String {
    format!("{value:.4}")
}

fn circle(fill: &'static str, cx: f64, cy: f64, r: f64) -> Node {
    jsx! { <circle fill={fill} cx={short(cx)} cy={short(cy)} r={short(r)} /> }
}
fn rect(fill: &'static str, [x, y, width, height]: [f64; 4], radius: Option<f64>) -> Node {
    let radius = radius.map(short);
    jsx! { <rect fill={fill} x={short(x)} y={short(y)} width={short(width)} height={short(height)} rx={radius.clone()} ry={radius} /> }
}
fn written(fill: &'static str, [x, y, width, height, rx, ry]: [&str; 6]) -> Node {
    jsx! { <rect fill={fill} x={x.to_owned()} y={y.to_owned()} width={width.to_owned()} height={height.to_owned()} rx={rx.to_owned()} ry={ry.to_owned()} /> }
}

/// Width by height of the phone sign.
const PHONE_ASPECT: f64 = 0.75;

fn masks_of(size: f64) -> Vec<Node> {
    let status = status_geometry(size, false);
    let StatusGeometry { size: dot, cx: center, radius: outer, .. } = status;
    let (c, r) = (center / size, outer / size);
    let plain = || circle(WHITE, 0.5, 0.5, 0.5);
    let whole = || circle(WHITE, c, c, r);

    let idle_radius = round(outer * 0.7) / size;
    let idle_center = c - round(outer * 0.35) / size;
    let bar_width = round(outer * 1.3) / size;
    let bar_height = round(outer * 0.4).max(2.0) / size;
    let ring = round(dot / 2.0 * 0.6) / size;

    let typing_width = round(dot * TYPING_WIDTH_MULTIPLIER);
    let longer = (typing_width - dot).max(0.0);
    let shift = longer * TYPING_BRIDGE_RIGHT_SHIFT_RATIO;
    let typing_height = dot / size;
    let typing = [(center - dot / 2.0 - longer + shift) / size, c - typing_height / 2.0, typing_width / size, typing_height];
    let left = (center - longer + shift) / size;
    let right = (center + shift) / size;
    let bridge = [left, (center - outer) / size, longer / size, (outer * 2.0) / size];

    let border = outer - dot / 2.0;
    let phone_height = round((dot / PHONE_ASPECT + 2.0) / 2.0) * 2.0;
    let phone_x = center - dot / 2.0;
    let phone_y = center + dot / 2.0 - phone_height / 2.0 - phone_height / 2.0;
    let phone_cut = [
        (phone_x - border) / size,
        (phone_y - border) / size,
        (dot + border * 2.0) / size,
        (phone_height + border * 2.0) / size,
    ];
    let phone_radius = (round(dot * 0.12) + border) / size;
    // The screen of the phone, in pixels inside the sign.
    let (screen_width, screen_height) = (dot * 0.72 + 4.0 - 4.0, phone_height * 0.7 + 2.0 - 2.0);
    let screen_x = phone_x + (dot - screen_width) / 2.0;
    let screen_y = phone_y + phone_height * 0.06 - 1.0 + 3.0;
    let screen_radius = screen_width.min(screen_height) * 0.1;
    let screen = [
        four((screen_x - phone_x) / dot),
        four((screen_y - phone_y) / phone_height),
        four(screen_width / dot),
        four(screen_height / phone_height * PHONE_ASPECT),
        four(screen_radius / dot),
        four(screen_radius / dot * PHONE_ASPECT),
    ];

    let named = |name: &str, shapes| mask(format!("flx-mask-{name}-{size}"), shapes);
    vec![
        named("avatar-plain", vec![plain()]),
        named("avatar-notch-circle", vec![plain(), circle(BLACK, c, c, r)]),
        named("avatar-notch-phone", vec![plain(), rect(BLACK, phone_cut, Some(phone_radius))]),
        named(
            "avatar-notch-typing",
            vec![plain(), circle(BLACK, right, c, r), rect(BLACK, bridge, None), circle(BLACK, left, c, r)],
        ),
        named("presence-online", vec![whole()]),
        named(
            "presence-online-mobile",
            vec![
                written(WHITE, ["0", "0", "1", "1", "0.12", "0.0900"]),
                written(BLACK, screen.each_ref().map(String::as_str)),
                jsx! { <ellipse fill={BLACK} cx="0.5" cy="0.83" rx="0.13" ry="0.0975" /> },
            ],
        ),
        named("presence-idle", vec![whole(), circle(BLACK, idle_center, idle_center, idle_radius)]),
        named(
            "presence-dnd",
            vec![
                whole(),
                rect(
                    BLACK,
                    [c - bar_width / 2.0, c - bar_height / 2.0, bar_width, bar_height],
                    Some(bar_height / 2.0),
                ),
            ],
        ),
        named("presence-offline", vec![whole(), circle(BLACK, c, c, ring)]),
        named("presence-typing", vec![rect(WHITE, typing, Some(r))]),
    ]
}

/// For a status that is drawn into a box of its own.
fn masks_of_any_size() -> [Node; 7] {
    let plain = || circle(WHITE, 0.5, 0.5, 0.5);
    let named = |name: &str, shapes| mask(format!("flx-mask-{name}"), shapes);
    [
        named("presence-online", vec![plain()]),
        named("presence-idle", vec![plain(), circle(BLACK, 0.25, 0.25, 0.375)]),
        named("presence-dnd", vec![plain(), rect(BLACK, [0.125, 0.375, 0.75, 0.25], Some(0.125))]),
        named("presence-offline", vec![plain(), circle(BLACK, 0.5, 0.5, 0.25)]),
        named("presence-typing", vec![rect(WHITE, [0.0, 0.0, 1.0, 1.0], Some(0.5))]),
        named(
            "presence-online-mobile",
            vec![
                written(WHITE, ["0", "0", "1", "1", "0.12", "0.09"]),
                written(BLACK, ["0.1400", "0.06", "0.72", "0.5250", "0.04", "0.03"]),
                jsx! { <ellipse fill={BLACK} cx="0.5" cy="0.83" rx="0.13" ry="0.098" /> },
            ],
        ),
        named("avatar-plain", vec![plain()]),
    ]
}
