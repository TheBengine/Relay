// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildBannerCollapse.ts

pub const GUILD_BANNER_DEFAULT_ASPECT_RATIO: f64 = 16.0 / 9.0;
const GUILD_BANNER_MAX_VIEWPORT_HEIGHT_FRACTION: f64 = 0.3;
pub const GUILD_BANNER_HEADER_GLASS_MAX_OPACITY: f64 = 0.72;
const GUILD_BANNER_HEADER_GLASS_DISTANCE: f64 = 16.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GuildBannerMetrics {
    pub container_width: f64,
    pub viewport_height: f64,
    pub header_height: f64,
    pub aspect_ratio: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GuildBannerGeometry {
    pub banner_height: f64,
    pub collapse_distance: f64,
}

pub fn resolve_guild_banner_geometry(metrics: GuildBannerMetrics) -> GuildBannerGeometry {
    let GuildBannerMetrics { container_width, viewport_height, header_height, aspect_ratio } = metrics;
    if container_width <= 0.0 || aspect_ratio <= 0.0 {
        return GuildBannerGeometry { banner_height: header_height, collapse_distance: 0.0 };
    }
    let ideal_height = container_width / aspect_ratio;
    let viewport_cap = if viewport_height > 0.0 {
        viewport_height * GUILD_BANNER_MAX_VIEWPORT_HEIGHT_FRACTION
    } else {
        f64::INFINITY
    };
    let banner_height = header_height.max(ideal_height.min(viewport_cap));
    GuildBannerGeometry { banner_height, collapse_distance: (banner_height - header_height).max(0.0) }
}

pub fn resolve_guild_banner_collapse_progress(scroll_top: f64, collapse_distance: f64) -> f64 {
    if collapse_distance <= 0.0 {
        return 0.0;
    }
    (scroll_top / collapse_distance).max(0.0).min(1.0)
}

pub fn resolve_guild_banner_header_glass_opacity(scroll_top: f64) -> f64 {
    if scroll_top <= 0.0 {
        return 0.0;
    }
    let ramp = (scroll_top / GUILD_BANNER_HEADER_GLASS_DISTANCE) * GUILD_BANNER_HEADER_GLASS_MAX_OPACITY;
    ramp.min(GUILD_BANNER_HEADER_GLASS_MAX_OPACITY)
}

pub fn is_guild_banner_header_frosted(scroll_top: f64) -> bool {
    resolve_guild_banner_header_glass_opacity(scroll_top) >= GUILD_BANNER_HEADER_GLASS_MAX_OPACITY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry() {
        let metrics =
            GuildBannerMetrics { container_width: 320.0, viewport_height: 1000.0, header_height: 56.0, aspect_ratio: 16.0 / 9.0 };
        let shown = |metrics| {
            let geometry = resolve_guild_banner_geometry(metrics);
            (geometry.banner_height, geometry.collapse_distance)
        };
        assert_eq!(shown(metrics), (180.0, 124.0));
        assert_eq!(shown(GuildBannerMetrics { viewport_height: 500.0, ..metrics }), (150.0, 94.0));
        assert_eq!(shown(GuildBannerMetrics { container_width: 0.0, ..metrics }), (56.0, 0.0));
    }

    #[test]
    fn scrolling() {
        assert_eq!(resolve_guild_banner_collapse_progress(62.0, 124.0), 0.5);
        assert_eq!(resolve_guild_banner_collapse_progress(-3.0, 124.0), 0.0);
        assert_eq!(resolve_guild_banner_collapse_progress(9.0, 0.0), 0.0);
        assert_eq!(resolve_guild_banner_header_glass_opacity(8.0), 0.36);
        assert!(!is_guild_banner_header_frosted(15.0) && is_guild_banner_header_frosted(16.0));
    }
}
