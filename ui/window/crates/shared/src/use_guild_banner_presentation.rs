// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useGuildBannerPresentation.ts

use super::guild_banner_collapse::*;
use super::use_animated_image_url::use_animated_image_url;
use super::use_should_animate::ShouldAnimateKind;
use base::constants::guild_constants::guild_features;
use state::Guild;
use ui_base::motion::{use_motion_value, use_transform, MotionValue};
use ui_base::state::sidebar_width::SIDEBAR_WIDTH_DEFAULT;
use view::prelude::*;

const HEADER_FALLBACK_HEIGHT: f64 = 56.0;

#[derive(Clone, Copy, PartialEq)]
struct Measurements {
    container_width: f64,
    header_height: f64,
    viewport_height: f64,
}

#[derive(Clone, PartialEq)]
pub struct GuildBannerPresentation {
    pub header_row_ref: Callback<Option<web::Element>>,
    pub hover_ref: Option<Callback<Option<web::Element>>>,
    pub image_url: Option<Str>,
    pub has_banner: bool,
    pub is_detached: bool,
    pub aspect_ratio: f64,
    pub banner_height: f64,
    pub collapse_distance: f64,
    pub collapsible: bool,
    pub frosted: bool,
    pub collapsed: bool,
    pub clip_shift: MotionValue,
    pub image_shift: MotionValue,
    pub image_opacity: MotionValue,
    pub glass_opacity: MotionValue,
    pub scrim_opacity: MotionValue,
}

fn viewport_height() -> f64 {
    dom::window().inner_height().ok().and_then(|height| height.as_f64()).unwrap_or(0.0)
}

pub fn use_guild_banner_presentation(guild: &Guild, scroll_y: &MotionValue) -> GuildBannerPresentation {
    let is_detached = guild.has_feature(guild_features::DETACHED_BANNER);
    let header_row_node = use_state(|| None::<HtmlElement>);
    let header_row_ref = use_callback((), move |node: Option<web::Element>| {
        header_row_node.set(node.map(JsCast::unchecked_into));
    });
    let measurements = use_state(|| Measurements {
        container_width: SIDEBAR_WIDTH_DEFAULT,
        header_height: HEADER_FALLBACK_HEIGHT,
        viewport_height: viewport_height(),
    });
    let row = header_row_node.get();
    use_layout_effect(
        row.clone(),
        with!((row) move || {
            let row = row?;
            let measure = with!((row) move || {
                let previous = untracked(|| measurements.get());
                let or = |size: i32, previous| if size == 0 { previous } else { f64::from(size) };
                measurements.set(Measurements {
                    container_width: or(row.offset_width(), previous.container_width),
                    header_height: or(row.offset_height(), previous.header_height),
                    viewport_height: viewport_height(),
                });
            });
            measure();
            let window = dom::window();
            let resized = || with!((measure) move |_: web::Event| measure());
            let visual_viewport = js_sys::Reflect::get(&window, &"visualViewport".into())
                .ok()
                .and_then(|viewport| viewport.dyn_into::<web::EventTarget>().ok());
            Some((
                Listener::new(&window, "resize", resized()),
                visual_viewport.map(|viewport| Listener::new(&viewport, "resize", resized())),
                ResizeWatch::new(&[&row], with!((measure) move |_| measure())),
            ))
        }),
    );
    let measurements = measurements.get();
    let aspect_ratio = match (guild.banner_width, guild.banner_height) {
        (Some(width), Some(height)) if width > 0 && height > 0 => {
            clamp_wide_asset_aspect_ratio(f64::from(width) / f64::from(height))
        }
        _ => GUILD_BANNER_DEFAULT_ASPECT_RATIO,
    };
    let static_banner_url = Some(guild_banner_url(guild, false)).filter(|url| !url.is_empty());
    let has_banner = static_banner_url.is_some();
    let shows_integrated_banner = has_banner && !is_detached;
    let geometry = if shows_integrated_banner {
        resolve_guild_banner_geometry(GuildBannerMetrics {
            container_width: measurements.container_width,
            viewport_height: measurements.viewport_height,
            header_height: measurements.header_height,
            aspect_ratio,
        })
    } else {
        GuildBannerGeometry { banner_height: measurements.header_height, collapse_distance: 0.0 }
    };
    let collapse_distance = geometry.collapse_distance;
    let progress = use_motion_value(0.0);
    let clip_shift = use_motion_value(0.0);
    let glass_opacity = use_motion_value(0.0);
    let image_shift = use_transform(&clip_shift, |value| -value);
    let image_opacity = use_transform(&progress, |value| 1.0 - value);
    let scrim_opacity = use_transform(&glass_opacity, |value| 1.0 - value / GUILD_BANNER_HEADER_GLASS_MAX_OPACITY);
    let frosted = use_state(|| false);
    let collapsed = use_state(|| false);
    let scroll_y = scroll_y.clone();
    let sync_to_scroll = use_callback(
        (clip_shift.clone(), collapse_distance, glass_opacity.clone(), progress.clone(), scroll_y.clone()),
        with!((clip_shift, glass_opacity, progress, scroll_y) move |()| {
            let scroll_top = scroll_y.get();
            let collapses = collapse_distance > 0.0;
            let next_progress = resolve_guild_banner_collapse_progress(scroll_top, collapse_distance);
            progress.set(next_progress);
            clip_shift.set(-next_progress * collapse_distance);
            glass_opacity.set(if collapses { resolve_guild_banner_header_glass_opacity(scroll_top) } else { 0.0 });
            frosted.set(collapses && is_guild_banner_header_frosted(scroll_top));
            collapsed.set(collapses && next_progress >= 1.0);
        }),
    );
    use_insertion_effect(
        (scroll_y.clone(), sync_to_scroll.clone()),
        with!((scroll_y, sync_to_scroll) move || scroll_y.on_change(move |_| sync_to_scroll.run())),
    );
    use_layout_effect(sync_to_scroll.clone(), move || sync_to_scroll.run());
    let animated_banner_url = (shows_integrated_banner && !collapsed.get())
        .then(|| guild_banner_url(guild, true))
        .filter(|url| !url.is_empty());
    let image = use_animated_image_url(
        static_banner_url.filter(|_| shows_integrated_banner),
        animated_banner_url,
        ShouldAnimateKind::Gif,
        None,
        false,
    );
    GuildBannerPresentation {
        header_row_ref,
        hover_ref: image.hover_ref,
        collapsible: image.image_url.is_some() && collapse_distance > 0.0,
        image_url: image.image_url,
        has_banner,
        is_detached,
        aspect_ratio,
        banner_height: geometry.banner_height,
        collapse_distance,
        frosted: frosted.get(),
        collapsed: collapsed.get(),
        clip_shift,
        image_shift,
        image_opacity,
        glass_opacity,
        scrim_opacity,
    }
}

/// AvatarUtils.getGuildBannerURL; empty without a banner.
pub fn guild_banner_url(guild: &Guild, animated: bool) -> Str {
    state::user::avatar_utils::get_guild_banner_url(guild.id, guild.banner.as_deref(), animated)
}
/// AssetImageGeometry.clampWideAssetAspectRatio: 16:9 to 32:9.
pub fn clamp_wide_asset_aspect_ratio(aspect_ratio: f64) -> f64 {
    aspect_ratio.clamp(16.0 / 9.0, 32.0 / 9.0)
}
