// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/render/html/utils/build-transform, render/dom/parse-transform, value/types/maps

//! How values are written into `style` and read from the page.

use super::Val;
use view::Str;

/// The parts of a transform, in the order they are written.
pub(crate) const TRANSFORMS: [&str; 18] = [
    "transformPerspective", "x", "y", "z", "translateX", "translateY", "translateZ", "scale", "scaleX", "scaleY",
    "scaleZ", "rotate", "rotateX", "rotateY", "rotateZ", "skew", "skewX", "skewY",
];
pub(crate) fn is_transform(name: &str) -> bool {
    TRANSFORMS.contains(&name)
}
/// What the browser can move without the main thread.
pub(crate) fn is_composited(name: &str) -> bool {
    matches!(name, "opacity" | "filter" | "clipPath" | "clip-path")
}
/// Lengths that `auto`, `%` and `px` can be measured for.
pub(crate) fn is_place(name: &str) -> bool {
    is_transform(name) || matches!(name, "width" | "height" | "top" | "left")
}

/// `flexBasis` -> `flex-basis`; what is written so already and `--names` stay.
pub(crate) fn kebab(name: &str) -> Str {
    if name.starts_with("--") || !name.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return name.to_owned().into();
    }
    let mut made = String::with_capacity(name.len() + 2);
    for letter in name.chars() {
        if letter.is_ascii_uppercase() {
            made.push('-');
        }
        made.push(letter.to_ascii_lowercase());
    }
    made.into()
}
/// `clip-path` -> `clipPath`, as the browser's animations want it.
pub(crate) fn camel(name: &str) -> String {
    let mut made = String::with_capacity(name.len());
    let mut up = false;
    for letter in name.chars() {
        if letter == '-' {
            up = true;
        } else {
            made.push(if std::mem::take(&mut up) { letter.to_ascii_uppercase() } else { letter });
        }
    }
    made
}

fn unit(name: &str) -> &'static str {
    match name {
        "x" | "y" | "z" | "translateX" | "translateY" | "translateZ" | "transformPerspective" => return "px",
        "rotate" | "rotateX" | "rotateY" | "rotateZ" | "skew" | "skewX" | "skewY" => return "deg",
        _ => {}
    }
    let name = kebab(name);
    let sized = matches!(
        name.as_str(),
        "width" | "height" | "max-width" | "max-height" | "top" | "right" | "bottom" | "left" | "font-size"
            | "background-position-x" | "background-position-y"
    );
    let family = ["padding", "margin", "inset"].iter().any(|start| name.starts_with(start));
    let border = name.starts_with("border-") && (name.ends_with("width") || name.ends_with("radius"));
    if sized || family || border { "px" } else { "" }
}

/// The value as CSS.
pub(crate) fn text(name: &str, value: &Val) -> Str {
    match value {
        Val::Num(number) => match name {
            "opacity" => number.clamp(0.0, 1.0).to_string().into(),
            "zIndex" | "z-index" => number.round().to_string().into(),
            _ => format!("{number}{}", unit(name)).into(),
        },
        Val::Text(text) => text.clone(),
        Val::Frames(frames) => frames.iter().rev().flatten().next().map(|last| self::text(name, last)).unwrap_or_default(),
    }
}

pub(crate) fn rest(name: &str) -> f64 {
    if name.contains("scale") { 1.0 } else { 0.0 }
}
pub(crate) fn is_at_rest(name: &str, value: &Val) -> bool {
    value.number() == rest(name)
}
/// `translateX(12px)`.
pub(crate) fn function(name: &str, value: &Val) -> String {
    let called = match name {
        "x" => "translateX",
        "y" => "translateY",
        "z" => "translateZ",
        "transformPerspective" => "perspective",
        other => other,
    };
    format!("{called}({})", text(name, value))
}
/// The whole transform; what does nothing is left out.
pub(crate) fn transform(value_of: impl Fn(&str) -> Option<Val>) -> String {
    let parts: Vec<String> = TRANSFORMS
        .iter()
        .filter_map(|name| value_of(name).filter(|value| !is_at_rest(name, value)).map(|value| function(name, &value)))
        .collect();
    if parts.is_empty() { "none".into() } else { parts.join(" ") }
}

/// One part of a computed `matrix(...)`.
pub(crate) fn part_of_matrix(transform: &str, name: &str) -> f64 {
    let numbers = |start: &str| -> Option<Vec<f64>> {
        let inside = transform.strip_prefix(start)?.strip_suffix(')')?;
        inside.split(',').map(|number| number.trim().parse().ok()).collect()
    };
    let degrees = |angle: f64| angle.to_degrees();
    let turn = |angle: f64| degrees(angle).rem_euclid(360.0);
    if let Some(&[a, b, c, d, e, f]) = numbers("matrix(").as_deref() {
        return match name {
            "x" | "translateX" => e,
            "y" | "translateY" => f,
            "scaleX" => a,
            "scaleY" => d,
            "scale" => (a.abs() + d.abs()) / 2.0,
            "rotate" | "rotateZ" => turn(b.atan2(a)),
            "skewX" => degrees(b.atan()),
            "skewY" => degrees(c.atan()),
            "skew" => (b.abs() + c.abs()) / 2.0,
            other => rest(other),
        };
    }
    if let Some(v) = numbers("matrix3d(").filter(|v| v.len() == 16) {
        let (across, down) = (v[0].hypot(v[1]), v[4].hypot(v[5]));
        return match name {
            "x" | "translateX" => v[12],
            "y" | "translateY" => v[13],
            "z" | "translateZ" => v[14],
            "scaleX" => across,
            "scaleY" => down,
            "scale" => (across + down) / 2.0,
            "rotate" | "rotateZ" => turn(v[1].atan2(v[0])),
            "rotateX" => turn(v[6].atan2(v[5])),
            "rotateY" => turn((-v[2]).atan2(v[0])),
            other => rest(other),
        };
    }
    rest(name)
}
