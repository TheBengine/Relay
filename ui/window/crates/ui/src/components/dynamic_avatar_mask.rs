// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/DynamicAvatarMask.tsx

use super::avatar_status_layout::AvatarStatusLayout;
use css::BaseAvatar as styles;
use view::prelude::*;

/// Where the status is drawn, from the right and the bottom of the avatar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AvatarStatusBox {
    pub width: f64,
    pub height: f64,
    pub right: f64,
    pub bottom: f64,
    pub radius: f64,
    pub cutout_padding: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DynamicAvatarMaskKind {
    Animated,
    Mobile,
    Round,
    Typing,
}

/// The mask of an avatar whose size or status has none in `SVGMasks`.
#[component]
pub fn DynamicAvatarMask(
    id: Str,
    kind: DynamicAvatarMaskKind,
    size: f64,
    layout: AvatarStatusLayout,
    status_box: AvatarStatusBox,
    animate_shape: bool,
    reduced_motion: bool,
) -> Node {
    let radius = layout.cutout_radius;
    let gap = status_box.cutout_padding;
    let cutout = match kind {
        DynamicAvatarMaskKind::Animated => {
            let x = size - status_box.right - status_box.width - gap;
            let y = size - status_box.bottom - status_box.height - gap;
            let (width, height) = (status_box.width + gap * 2.0, status_box.height + gap * 2.0);
            let corner = status_box.radius + gap;
            let class = animate_shape
                .then(|| cx![styles::animatedMaskShape, (reduced_motion, styles::animatedMaskReducedMotion)]);
            let shape = animate_shape.then(|| {
                style! {
                    "--avatar-mask-x" => px(x),
                    "--avatar-mask-y" => px(y),
                    "--avatar-mask-width" => px(width),
                    "--avatar-mask-height" => px(height),
                    "--avatar-mask-radius" => px(corner),
                }
            });
            jsx! {
                <rect fill="black" x={x} y={y} width={width} height={height} rx={corner} ry={corner}
                    className={class} style={shape} data-flx="ui.base-avatar.dynamic-avatar-mask.animated-cutout" />
            }
        }
        DynamicAvatarMaskKind::Typing => {
            let longer = (layout.inner_typing_width - layout.inner_status_width).max(0.0);
            let shift = layout.inner_status_right - layout.inner_typing_right;
            let left = layout.cutout_cx - longer + shift;
            jsx! { <>
                <circle fill="black" cx={layout.cutout_cx + shift} cy={layout.cutout_cy} r={radius}
                    data-flx="ui.base-avatar.dynamic-avatar-mask.typing-right" />
                <rect fill="black" x={left} y={layout.cutout_cy - radius} width={longer} height={radius * 2.0}
                    data-flx="ui.base-avatar.dynamic-avatar-mask.typing-bridge" />
                <circle fill="black" cx={left} cy={layout.cutout_cy} r={radius}
                    data-flx="ui.base-avatar.dynamic-avatar-mask.typing-left" />
            </> }
        }
        DynamicAvatarMaskKind::Mobile => {
            let (width, height) = (layout.inner_status_width, layout.inner_status_height);
            let corner = (width * 0.1).max(1.0) + gap;
            jsx! {
                <rect fill="black" x={layout.cutout_cx - width / 2.0 - gap} y={layout.cutout_cy - height / 2.0 - gap}
                    width={width + gap * 2.0} height={height + gap * 2.0} rx={corner} ry={corner}
                    data-flx="ui.base-avatar.dynamic-avatar-mask.mobile" />
            }
        }
        DynamicAvatarMaskKind::Round => jsx! {
            <circle fill="black" cx={layout.cutout_cx} cy={layout.cutout_cy} r={radius}
                data-flx="ui.base-avatar.dynamic-avatar-mask.round" />
        },
    };
    let half = size / 2.0;
    jsx! {
        <defs data-flx="ui.base-avatar.dynamic-avatar-mask.defs">
            <mask id={id} maskUnits="userSpaceOnUse" x={0} y={0} width={size} height={size}
                data-flx="ui.base-avatar.dynamic-avatar-mask.mask">
                <circle fill="white" cx={half} cy={half} r={half} data-flx="ui.base-avatar.dynamic-avatar-mask.base" />
                {cutout}
            </mask>
        </defs>
    }
}
