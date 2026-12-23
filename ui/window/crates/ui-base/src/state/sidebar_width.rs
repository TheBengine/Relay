// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/SidebarWidth.ts

use crate::theme::rem_from_px::rem_from_px;
use crate::utils::js::round;
use host::storage::{app, keys::UI_SIDEBAR_WIDTH};
use view::prelude::*;

pub const SIDEBAR_WIDTH_MIN: f64 = 200.0;
pub const SIDEBAR_WIDTH_MAX: f64 = 480.0;
pub const SIDEBAR_WIDTH_DEFAULT: f64 = 320.0;

rx::store!(pub fn sidebar_width() -> SidebarWidth = SidebarWidth::new(););

/// How wide the user made the list of channels, in px at the usual text size.
pub struct SidebarWidth {
    width: Obs<Option<f64>>,
}

pub fn clamp_sidebar_width(value: f64) -> f64 {
    round(value).min(SIDEBAR_WIDTH_MAX).max(SIDEBAR_WIDTH_MIN)
}

fn stored() -> Option<f64> {
    let text = app().get(UI_SIDEBAR_WIDTH).filter(|text| !text.is_empty())?;
    let number = JsValue::from_str(&text).unchecked_into_f64();
    number.is_finite().then(|| clamp_sidebar_width(number))
}

impl SidebarWidth {
    fn new() -> Self {
        app()
            .on_change(|change| {
                if change.external && change.key.as_deref().is_none_or(|key| key == UI_SIDEBAR_WIDTH) {
                    sidebar_width().width.set(stored());
                }
            })
            .forever();
        Self { width: Obs::new(stored()) }
    }

    /// `None` while the user has not chosen any.
    pub fn width(&self) -> Option<f64> {
        self.width.get()
    }
    pub fn css_value(&self) -> Option<Str> {
        self.width.get().map(rem_from_px)
    }
    /// Answers what it became.
    pub fn set_width(&self, width: f64, persist: bool) -> f64 {
        let clamped = clamp_sidebar_width(width);
        self.width.set(Some(clamped));
        if persist {
            app().set(UI_SIDEBAR_WIDTH, clamped.to_string());
        }
        clamped
    }
    pub fn reset(&self) {
        self.width.set(None);
        app().remove(UI_SIDEBAR_WIDTH);
    }
}
