// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/layout/RemFromPx.ts

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web::{Document, MediaQueryList};

pub const REM_BASE_PX: f64 = 16.0;

/// `17px` as `1.0625rem`, rounded as the source rounds it.
pub fn rem_from_px(px: impl Into<f64>) -> Str {
    let rounded = (px.into() / REM_BASE_PX * 1e5 + 0.5).floor() / 1e5;
    format!("{}rem", if rounded == 0.0 { 0.0 } else { rounded }).into()
}

thread_local! {
    /// Popped out windows are documents of their own.
    static SCALES: RefCell<Vec<(Document, f64)>> = const { RefCell::new(Vec::new()) };
}

fn read(document: &Document) -> f64 {
    let size = || {
        let style = document.default_view()?.get_computed_style(&document.document_element()?).ok()??;
        style.get_property_value("font-size").ok()?.trim_end_matches("px").parse::<f64>().ok()
    };
    size().filter(|size| size.is_finite() && *size > 0.0).map_or(1.0, |size| size / REM_BASE_PX)
}

/// How much larger the page's text is than usual.
pub fn rem_scale(document: &Document) -> f64 {
    if let Some(scale) =
        SCALES.with(|scales| scales.borrow().iter().find(|(known, _)| known == document).map(|(_, scale)| *scale))
    {
        return scale;
    }
    let scale = read(document);
    SCALES.with(|scales| scales.borrow_mut().push((document.clone(), scale)));
    scale
}

/// Forgets what was read; `None` for every document.
pub fn clear_rem_scale(document: Option<&Document>) {
    SCALES.with(|scales| match document {
        Some(document) => scales.borrow_mut().retain(|(known, _)| known != document),
        None => scales.borrow_mut().clear(),
    });
}

/// Watches what the text size of this document depends on, until dropped.
#[must_use = "watching ends when this is dropped"]
pub struct RemScaleTracking {
    document: Document,
    _resize: Listener,
    _resolution: Rc<RefCell<Option<Listener>>>,
}

impl RemScaleTracking {
    pub fn start(document: &Document) -> Option<Self> {
        let window = document.default_view()?;
        let resolution = Rc::<RefCell<Option<Listener>>>::default();
        let seen = Rc::new(Cell::new((window.device_pixel_ratio(), width(&window))));
        let changed: Rc<dyn Fn()> = Rc::new_cyclic(|again: &std::rc::Weak<_>| {
            let (window, document, resolution) = (window.clone(), document.clone(), resolution.clone());
            let (seen, again) = (seen.clone(), again.clone() as std::rc::Weak<dyn Fn()>);
            move || {
                seen.set((window.device_pixel_ratio(), width(&window)));
                clear_rem_scale(Some(&document));
                watch_resolution(&window, &resolution, &again);
            }
        });
        let weak = Rc::downgrade(&changed);
        let resize = Listener::new(&window, "resize", {
            let window = window.clone();
            move |_: web::Event| {
                if seen.get() != (window.device_pixel_ratio(), width(&window)) {
                    changed()
                }
            }
        });
        watch_resolution(&window, &resolution, &weak);
        clear_rem_scale(Some(document));
        Some(Self { document: document.clone(), _resize: resize, _resolution: resolution })
    }
}
impl Drop for RemScaleTracking {
    fn drop(&mut self) {
        clear_rem_scale(Some(&self.document));
    }
}

fn width(window: &web::Window) -> f64 {
    window.inner_width().ok().and_then(|width| width.as_f64()).unwrap_or(0.0)
}

fn watch_resolution(window: &web::Window, kept: &Rc<RefCell<Option<Listener>>>, changed: &std::rc::Weak<dyn Fn()>) {
    let query: Option<MediaQueryList> =
        window.match_media(&format!("(resolution: {}dppx)", window.device_pixel_ratio())).ok().flatten();
    let changed = changed.clone();
    let next = query.filter(MediaQueryList::matches).map(|query| {
        Listener::new(&query, "change", move |_: web::Event| {
            if let Some(changed) = changed.upgrade() {
                changed()
            }
        })
    });
    // Dropping a listener inside its own call would free the closure that runs.
    if let Some(old) = kept.replace(next) {
        view::set_timeout(0, move || drop(old));
    }
}
