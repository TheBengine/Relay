// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/skeleton/{SkeletonBlock,SkeletonCircle,SkeletonLine}.tsx, SkeletonStyle.ts and
// SkeletonSeed.ts

//! The grey shapes that stand where something is still loading.

use css::Skeleton as styles;
use view::prelude::*;

const FLX: &str = crate::controls::FLX;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Emphasis {
    Strong,
    Default,
    Muted,
}

fn classes(radius: &'static str, emphasis: Emphasis, class_name: &'static str) -> Str {
    let emphasis = match emphasis {
        Emphasis::Strong => styles::emphasisStrong,
        Emphasis::Default => "",
        Emphasis::Muted => styles::emphasisMuted,
    };
    cx![FLX, styles::skeleton, radius, emphasis, class_name]
}

fn dimensions(width: impl Into<Str>, height: impl Into<Str>) -> Style {
    style! { "--skeleton-width" => width.into(), "--skeleton-height" => height.into() }
}

pub fn line(width: impl Into<Str>, height: &'static str, emphasis: Emphasis, class_name: &'static str) -> Node {
    jsx! {
        <flx-skeleton-line className={classes(styles::radiusPill, emphasis, class_name)} style={dimensions(width, height)}
            data-flx="app.skeleton.skeleton-line.flx-skeleton-line" />
    }
}

pub fn circle(size: &'static str, class_name: &'static str) -> Node {
    jsx! {
        <flx-skeleton-circle className={classes(styles::radiusCircle, Emphasis::Default, class_name)}
            style={dimensions(size, size)} data-flx="app.skeleton.skeleton-circle.flx-skeleton-circle" />
    }
}

/// `radius`: a class of `css::Skeleton`.
pub fn block(width: impl Into<Str>, height: impl Into<Str>, radius: &'static str, class_name: &'static str) -> Node {
    jsx! {
        <flx-skeleton-block className={classes(radius, Emphasis::Muted, class_name)} style={dimensions(width, height)}
            data-flx="app.skeleton.skeleton-block.flx-skeleton-block" />
    }
}

/// `createSkeletonRandomFromKey`: the same row of numbers every time.
pub fn random_from_key(key: &str) -> impl FnMut() -> f64 {
    let hash = key.encode_utf16().fold(2_166_136_261u32, |hash, unit| (hash ^ u32::from(unit)).wrapping_mul(16_777_619));
    let mut state = if hash == 0 { 0x9e37_79b9 } else { hash };
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f64::from(state) / 4_294_967_296.0
    }
}
