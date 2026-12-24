// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/state/QuickCssPanelLayout.ts

//! Where the panel stands: over the window, or at its left or right side.

use host::storage::{app, keys};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ui_base::panes::{FreeResizeRect, PaneSize};
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelMode {
    Floating,
    DockLeft,
    DockRight,
}
impl PanelMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Floating => "floating",
            Self::DockLeft => "dock-left",
            Self::DockRight => "dock-right",
        }
    }
}

pub type PanelRect = FreeResizeRect;

/// The window; `top` is where its title bar ends.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PanelViewport {
    pub width: f64,
    pub height: f64,
    pub top: f64,
}

pub const PANEL_EDGE_PADDING: f64 = 16.0;
pub const PANEL_MIN_SIZE: PaneSize = PaneSize { width: 420.0, height: 360.0 };
const PANEL_DEFAULT_SIZE: PaneSize = PaneSize { width: 600.0, height: 640.0 };
const DOCK_DEFAULT_WIDTH: f64 = 480.0;
const DOCK_MIN_WIDTH: f64 = 360.0;
const DOCK_MAX_VIEWPORT_RATIO: f64 = 0.6;
const APP_MIN_WIDTH_BESIDE_DOCK: f64 = 940.0;

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    if !value.is_finite() || max < min { min } else { value.max(min).min(max) }
}
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn clamp_floating_rect(rect: PanelRect, viewport: PanelViewport) -> PanelRect {
    let max_width = (viewport.width - PANEL_EDGE_PADDING * 2.0).max(0.0);
    let max_height = (viewport.height - viewport.top - PANEL_EDGE_PADDING * 2.0).max(0.0);
    let width = round(clamp(rect.width, PANEL_MIN_SIZE.width.min(max_width), max_width));
    let height = round(clamp(rect.height, PANEL_MIN_SIZE.height.min(max_height), max_height));
    PanelRect {
        x: round(clamp(rect.x, PANEL_EDGE_PADDING, viewport.width - width - PANEL_EDGE_PADDING)),
        y: round(clamp(rect.y, viewport.top + PANEL_EDGE_PADDING, viewport.height - height - PANEL_EDGE_PADDING)),
        width,
        height,
    }
}
fn default_floating_rect(viewport: PanelViewport) -> PanelRect {
    let PaneSize { width, height } = PANEL_DEFAULT_SIZE;
    let (x, y) = (viewport.width - width - PANEL_EDGE_PADDING, viewport.height - height - PANEL_EDGE_PADDING);
    clamp_floating_rect(PanelRect { x, y, width, height }, viewport)
}
pub fn clamp_dock_width(width: f64, viewport: PanelViewport) -> f64 {
    let max = (viewport.width * DOCK_MAX_VIEWPORT_RATIO).floor().min(viewport.width - APP_MIN_WIDTH_BESIDE_DOCK);
    round(clamp(width, DOCK_MIN_WIDTH, DOCK_MIN_WIDTH.max(max)))
}
pub fn can_dock_panel(viewport: PanelViewport) -> bool {
    viewport.width - APP_MIN_WIDTH_BESIDE_DOCK >= DOCK_MIN_WIDTH
}

#[derive(Clone, Copy)]
struct Layout {
    mode: PanelMode,
    floating_rect: Option<PanelRect>,
    dock_width: f64,
}

fn read(stored: Option<Str>) -> Layout {
    let stored: Value = stored.and_then(|stored| serde_json::from_str(&stored).ok()).unwrap_or_default();
    let rect = &stored["floatingRect"];
    let number = |name: &str| rect[name].as_f64();
    let rect = || Some(PanelRect { x: number("x")?, y: number("y")?, width: number("width")?, height: number("height")? });
    Layout {
        mode: serde_json::from_value(stored["mode"].clone()).unwrap_or(PanelMode::Floating),
        floating_rect: rect(),
        dock_width: stored["dockWidth"].as_f64().unwrap_or(DOCK_DEFAULT_WIDTH),
    }
}

rx::store! {
    pub fn panel_layout() -> PanelLayout = PanelLayout(Obs::new(read(app().get(keys::QUICK_CSS_EDITOR_PANEL_LAYOUT))));
}
pub struct PanelLayout(Obs<Layout>);

impl PanelLayout {
    /// The window can be too narrow to stand beside.
    pub fn mode(&self, viewport: PanelViewport) -> PanelMode {
        if can_dock_panel(viewport) { self.0.get().mode } else { PanelMode::Floating }
    }
    pub fn rect(&self, viewport: PanelViewport) -> PanelRect {
        let layout = self.0.get();
        let mode = self.mode(viewport);
        if mode == PanelMode::Floating {
            return layout.floating_rect.map_or_else(|| default_floating_rect(viewport), |rect| clamp_floating_rect(rect, viewport));
        }
        let width = clamp_dock_width(layout.dock_width, viewport);
        PanelRect {
            x: if mode == PanelMode::DockLeft { 0.0 } else { viewport.width - width },
            y: viewport.top,
            width,
            height: (viewport.height - viewport.top).max(0.0),
        }
    }
    fn change(&self, change: impl FnOnce(&mut Layout)) {
        self.0.update(change);
        let layout = self.0.get_untracked();
        let rect = layout.floating_rect.map(|rect| json!({"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height}));
        let stored = json!({"mode": layout.mode, "floatingRect": rect, "dockWidth": layout.dock_width});
        app().set(keys::QUICK_CSS_EDITOR_PANEL_LAYOUT, stored.to_string());
    }
    pub fn set_mode(&self, mode: PanelMode) {
        self.change(|layout| layout.mode = mode);
    }
    /// `None`: where it stands by itself.
    pub fn set_floating_rect(&self, rect: Option<PanelRect>) {
        self.change(|layout| layout.floating_rect = rect);
    }
    pub fn set_dock_width(&self, width: f64) {
        self.change(|layout| layout.dock_width = width);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_in_the_window() {
        let viewport = PanelViewport { width: 1440.0, height: 900.0, top: 0.0 };
        let usual = default_floating_rect(viewport);
        assert_eq!((usual.x, usual.y, usual.width, usual.height), (824.0, 244.0, 600.0, 640.0));
        let far = clamp_floating_rect(PanelRect { x: -50.0, y: 5000.0, width: 10.0, height: 9000.0 }, viewport);
        assert_eq!((far.x, far.y, far.width, far.height), (16.0, 16.0, 420.0, 868.0));
        assert_eq!(clamp_dock_width(9999.0, viewport), 500.0);
        assert!(!can_dock_panel(PanelViewport { width: 1299.0, ..viewport }));
    }
}
