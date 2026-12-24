// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/focus_ring/FocusRingContext.ts

use super::focus_ring_types::{ShowOpts, FOCUS_RING_COLOR_CSS_PROPERTY, FOCUS_RING_RADIUS_CSS_PROPERTY};
use crate::utils::js::parse_int;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::web::{CssStyleDeclaration, DomRect, Element};

/// Knows around what the ring of one `FocusRingScope` stands. Cheap to clone; clones are the same manager.
#[derive(Clone)]
pub struct FocusRingContextManager(Rc<Inner>);

#[derive(Default)]
struct Inner {
    shown: RefCell<Shown>,
    container: RefCell<Option<Element>>,
    invalidate: RefCell<Option<Callback>>,
}

#[derive(Clone, Default)]
struct Shown {
    target: Option<Element>,
    /// The target and all around it, with their live styles.
    ancestors: Vec<(Element, CssStyleDeclaration)>,
    opts: ShowOpts,
}

thread_local! {
    static ACTIVE: RefCell<Option<FocusRingContextManager>> = const { RefCell::new(None) };
    static GLOBAL: FocusRingContextManager = {
        let manager = FocusRingContextManager::new();
        manager.set_container(Some(dom::body().into()));
        manager
    };
}

pub static FOCUS_RING_CONTEXT: Context<FocusRingContextManager> =
    Context::new(|| GLOBAL.with(FocusRingContextManager::clone));

impl PartialEq for FocusRingContextManager {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Default for FocusRingContextManager {
    fn default() -> Self {
        Self::new()
    }
}

impl FocusRingContextManager {
    pub fn new() -> Self {
        Self(Rc::default())
    }

    pub fn set_container(&self, container: Option<Element>) {
        self.0.container.replace(container);
    }

    pub(super) fn on_invalidate(&self, draw: Option<Callback>) {
        self.0.invalidate.replace(draw);
    }

    /// Measures and draws the ring again.
    pub fn invalidate(&self) {
        let draw = self.0.invalidate.borrow().clone();
        if let Some(draw) = draw {
            draw.run();
        }
    }

    pub fn show_for_element(&self, element: &Element, opts: ShowOpts) {
        let shown = Shown { target: Some(element.clone()), ancestors: ancestors(element), opts };
        self.0.shown.replace(shown);
        let before = ACTIVE.replace(Some(self.clone()));
        if let Some(before) = before.filter(|before| before != self) {
            before.hide();
        }
        self.invalidate();
    }

    pub fn hide(&self) {
        self.0.shown.take();
        self.invalidate();
    }

    pub fn is_visible(&self) -> bool {
        self.0.shown.borrow().target.is_some()
    }

    pub fn target_element(&self) -> Option<Element> {
        self.0.shown.borrow().target.clone()
    }

    pub fn class_name(&self) -> Option<Str> {
        self.0.shown.borrow().opts.class_name.clone()
    }

    fn stacking_layer(&self, shown: &Shown) -> Option<i32> {
        for (element, style) in &shown.ancestors {
            let z_index = style.get_property_value("z-index").ok().and_then(|z_index| parse_int(&z_index));
            if let Some(z_index) = z_index {
                return Some(z_index as i32 + 1);
            }
            if Some(element) == self.0.container.borrow().as_ref() {
                break;
            }
        }
        None
    }

    fn ring_box(&self, shown: &Shown, rect: &DomRect) -> Style {
        let Some(container) = self.0.container.borrow().clone() else { return Style::new() };
        let around = container.get_bounding_client_rect();
        let offset = shown.opts.offset;
        style! {
            "top" => px(f64::from(container.scroll_top()) + rect.top() - around.top() + offset.top),
            "width" => px(rect.width() - (offset.right + offset.left)),
            "height" => px(rect.height() - (offset.bottom + offset.top)),
            "left" => px(f64::from(container.scroll_left()) + rect.left() - around.left() + offset.left),
        }
    }

    pub fn style(&self) -> Style {
        let shown = self.0.shown.borrow().clone();
        let Some(target) = &shown.target else { return Style::new() };
        self.ring_box(&shown, &target.get_bounding_client_rect())
            .with("z-index", shown.opts.z_index.or_else(|| self.stacking_layer(&shown)))
            .with(FOCUS_RING_COLOR_CSS_PROPERTY, "var(--focus-primary)")
            .with(FOCUS_RING_RADIUS_CSS_PROPERTY, corner_radii(&shown))
    }
}

fn ancestors(element: &Element) -> Vec<(Element, CssStyleDeclaration)> {
    std::iter::successors(Some(element.clone()), |element| element.parent_element())
        .filter_map(|element| {
            let style = dom::window().get_computed_style(&element).ok().flatten()?;
            Some((element, style))
        })
        .collect()
}

fn corner_radii(shown: &Shown) -> Option<Str> {
    let (_, style) = shown.ancestors.first()?;
    let corners = ["top-left", "top-right", "bottom-right", "bottom-left"].map(|corner| {
        style
            .get_property_value(&format!("border-{corner}-radius"))
            .ok()
            .filter(|radius| parse_int(radius).is_some_and(|radius| radius > 0.0))
            .unwrap_or_else(|| "0".into())
    });
    corners.iter().any(|corner| corner != "0").then(|| corners.join(" ").into())
}
