// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/GifPickerLoadingSkeletonGrid.tsx
// and GifPickerLoadingSkeletonGridLayout.ts

use crate::channel::pickers::shared::compute_columns::{compute_masonry_columns, MASONRY_TILE_SPACING_PX};
use crate::channel::pickers::shared::masonry_virtual_grid::MASONRY_PADDING_PX;
use crate::channel::pickers::shared::tile_flow_solver::{solve, FlowSettings, TileBox};
use css::GifPicker as styles;
use ui_base::accessibility::accessibility;
use ui_base::motion::{self, Transition};
use ui_base::target;
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

/// Key, width, height, and after how many seconds it comes.
type Spec = (&'static str, f64, f64, f64);

const SPECS: [Spec; 28] = [
    ("square-255", 255.0, 255.0, 0.0),
    ("wide-640-358", 640.0, 358.0, 0.035),
    ("wide-480-270", 480.0, 270.0, 0.07),
    ("near-square-640-584", 640.0, 584.0, 0.105),
    ("wide-640-360", 640.0, 360.0, 0.025),
    ("wide-640-356", 640.0, 356.0, 0.06),
    ("square-640", 640.0, 640.0, 0.095),
    ("landscape-244-160", 244.0, 160.0, 0.13),
    ("landscape-498-296", 498.0, 296.0, 0.045),
    ("square-400", 400.0, 400.0, 0.08),
    ("portrait-325-498", 325.0, 498.0, 0.115),
    ("portrait-400-498", 400.0, 498.0, 0.15),
    ("panorama-498-200", 498.0, 200.0, 0.065),
    ("landscape-300-170", 300.0, 170.0, 0.1),
    ("square-498", 498.0, 498.0, 0.135),
    ("half-wide-498-249", 498.0, 249.0, 0.17),
    ("landscape-360-216", 360.0, 216.0, 0.09),
    ("landscape-640-428", 640.0, 428.0, 0.125),
    ("near-square-244-240", 244.0, 240.0, 0.16),
    ("landscape-498-278", 498.0, 278.0, 0.195),
    ("portrait-640-602", 640.0, 602.0, 0.145),
    ("half-wide-400-200", 400.0, 200.0, 0.18),
    ("landscape-640-292", 640.0, 292.0, 0.215),
    ("portrait-498-407", 498.0, 407.0, 0.25),
    ("square-232", 232.0, 232.0, 0.075),
    ("landscape-640-352", 640.0, 352.0, 0.11),
    ("portrait-498-468", 498.0, 468.0, 0.155),
    ("panorama-365-182", 365.0, 182.0, 0.205),
];

fn build_layout(width: f64, height: f64) -> Vec<(Spec, TileBox)> {
    let scale = app_rem_scale();
    let padding = MASONRY_PADDING_PX * scale;
    let columns = compute_masonry_columns(width, 2);
    let settings = FlowSettings {
        viewport_span: width,
        lane_count: columns,
        spacing: MASONRY_TILE_SPACING_PX * scale,
        padding,
        extra_height: 0.0,
    };
    if width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    let flow = solve(&SPECS.map(|(_, width, height, _)| height / width), &settings);
    let placed = SPECS
        .into_iter()
        .zip(&flow.tiles)
        .map(|(spec, tile)| (spec, TileBox { top: tile.at.top + padding, ..tile.at }));
    placed.filter(|(_, at)| at.width > 0.0 && at.top <= height + padding * 2.0).collect()
}

#[component]
pub fn GifPickerLoadingSkeletonGrid() -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let viewport_size = use_state(|| (0.0, 0.0));
    let reduced_motion = accessibility().use_reduced_motion();
    use_layout_effect((), move || {
        let element = container.get()?;
        let update = with!((element) move || {
            let rect = element.get_bounding_client_rect();
            viewport_size.set((rect.width(), rect.height()));
        });
        update();
        Some(ResizeWatch::new(&[&element], move |_| update()))
    });
    let (width, height) = viewport_size.get();
    let layout = use_memo((width, height), || build_layout(width, height));
    let blobs = layout.into_iter().map(|((key, _, _, delay), at)| {
        let (initial, transition) = if reduced_motion {
            (target! { "opacity" => 1, "y" => 0 }, Transition::tween(0.0))
        } else {
            (target! { "opacity" => 0, "y" => 14 }, Transition::tween(0.42).delay(delay).ease([0.22, 1.0, 0.36, 1.0]))
        };
        let place = style! {
            "left" => px(at.left),
            "top" => px(at.top),
            "width" => px(at.width),
            "height" => px(at.height),
        };
        jsx! {
            <motion::Div key={key} className={styles::loadingSkeletonBlob} initial={initial}
                animate={target! { "opacity" => 1, "y" => 0 }} transition={transition} style={place}
                data-flx="channel.pickers.gif.gif-picker-loading-skeleton-grid.loading-skeleton-blob" />
        }
    });
    jsx! {
        <div ref={container} className={styles::loadingSkeletonGrid} aria-hidden="true"
            data-flx="channel.pickers.gif.gif-picker-loading-skeleton-grid">{blobs.collect::<Vec<_>>()}</div>
    }
}
