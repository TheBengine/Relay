// SPDX-License-Identifier: AGPL-3.0-or-later
// After useFloating of @floating-ui/react-dom and @floating-ui/react

use super::auto_update::{auto_update, AutoUpdate};
use super::compute::{compute_position, Data, Strategy};
use super::elements::{document_of, window_of, Reference};
use super::geometry::round;
use super::interactions::{Bus, OpenChange, Reason, Shared};
use super::middleware::Middleware;
use super::Placement;
use view::prelude::*;
use view::web::Element;

/// The options of [`use_floating`]; leave out the rest with `..FloatingOptions::default()`.
#[derive(Clone)]
pub struct FloatingOptions {
    /// Only so that `is_positioned` begins anew each time it opens.
    pub open: Option<bool>,
    pub on_open_change: Option<Callback<OpenChange>>,
    pub placement: Placement,
    pub strategy: Strategy,
    pub middleware: Vec<Middleware>,
    /// `whileElementsMounted: autoUpdate`.
    pub while_mounted: Option<AutoUpdate>,
    /// Instead of `ref={floating.set_reference}`.
    pub reference: Option<Reference>,
    /// Instead of `ref={floating.set_floating}`.
    pub floating: Option<Element>,
}
impl Default for FloatingOptions {
    fn default() -> Self {
        Self {
            open: None,
            on_open_change: None,
            placement: Placement::BOTTOM,
            strategy: Strategy::Absolute,
            middleware: Vec::new(),
            while_mounted: None,
            reference: None,
            floating: None,
        }
    }
}

#[derive(Clone, PartialEq)]
struct Placed {
    x: f64,
    y: f64,
    placement: Placement,
    data: Data,
    is_positioned: bool,
}

/// What [`use_floating`] answers: the place, the refs to give away, and what the
/// interaction hooks and `FloatingFocusManager` need (the source's `context`).
#[derive(Clone, PartialEq)]
pub struct Floating {
    pub x: f64,
    pub y: f64,
    /// May differ from the wanted one.
    pub placement: Placement,
    pub strategy: Strategy,
    pub data: Data,
    /// False until the first place is known: keep it hidden so long.
    pub is_positioned: bool,
    pub open: bool,
    /// `ref={floating.set_reference}`.
    pub set_reference: Callback<Option<Element>>,
    /// Another place than the element that is clicked, or one without an element.
    pub set_position_reference: Callback<Option<Reference>>,
    /// `ref={floating.set_floating}`.
    pub set_floating: Callback<Option<Element>>,
    /// Look again, for example when the content has changed.
    pub update: Callback,
    pub elements: Elements,
    pub refs: Refs,
    pub id: Str,
    pub(crate) change: Callback<OpenChange>,
    pub(crate) shared: Ref<Shared>,
    pub(crate) bus: Bus,
}

/// The elements as of this render.
#[derive(Clone, PartialEq, Default)]
pub struct Elements {
    pub reference: Option<Reference>,
    /// Never one without an element.
    pub dom_reference: Option<Element>,
    pub floating: Option<Element>,
}

/// The newest elements, for handlers.
#[derive(Clone, Copy, PartialEq)]
pub struct Refs {
    pub reference: Ref<Option<Reference>>,
    pub dom_reference: Ref<Option<Element>>,
    pub floating: Ref<Option<Element>>,
}

impl Floating {
    /// `floatingStyles`: `position`, `left`, `top` and the transform that moves it there.
    pub fn styles(&self) -> Style {
        let style = Style::new().with("position", self.strategy.as_str()).with("left", "0px").with("top", "0px");
        let Some(floating) = &self.elements.floating else { return style };
        let ratio = Some(window_of(floating).device_pixel_ratio()).filter(|ratio| *ratio != 0.0).unwrap_or(1.0);
        let on_pixel = |value: f64| round(value * ratio) / ratio;
        let style = style.with("transform", format!("translate({}px, {}px)", on_pixel(self.x), on_pixel(self.y)));
        if ratio >= 1.5 { style.with("will-change", "transform") } else { style }
    }

    /// `context.onOpenChange(open, event, reason)`.
    pub fn change_open(&self, open: bool, event: Option<&web::Event>, reason: Reason) {
        self.change.call(OpenChange { open, event: event.cloned(), reason });
    }

    pub(crate) fn document(&self) -> web::Document {
        self.elements.floating.as_deref().map_or_else(dom::document, document_of)
    }
}

/// `useFloating(options)` of `@floating-ui/react`.
pub fn use_floating(options: FloatingOptions) -> Floating {
    let FloatingOptions { open, on_open_change, placement, strategy, middleware, while_mounted, reference, floating } = options;
    let placed = use_state(|| Placed { x: 0.0, y: 0.0, placement, data: Data::default(), is_positioned: false });
    let refs = Refs {
        reference: use_ref(|| None),
        dom_reference: use_ref(|| None),
        floating: use_ref(|| None),
    };
    let kept_middleware = use_ref(|| middleware.clone());
    if kept_middleware.with(|kept| *kept != middleware) {
        kept_middleware.set(middleware);
    }
    let middleware = kept_middleware.get();

    // What was given with `ref={}`.
    let own_reference = use_state(|| None::<Reference>);
    let own_dom_reference = use_state(|| None::<Element>);
    let own_floating = use_state(|| None::<Element>);
    let position_reference = use_state(|| None::<Reference>);
    let place_reference = move |node: Option<Reference>| {
        if refs.reference.with(|known| *known != node) {
            refs.reference.set(node.clone());
            own_reference.set(node);
        }
    };
    let set_reference = use_callback((), move |node: Option<Element>| {
        refs.dom_reference.set(node.clone());
        own_dom_reference.set(node.clone());
        if refs.reference.with(|known| !matches!(known, Some(Reference::Virtual(_)))) {
            place_reference(node.map(Reference::Element));
        }
    });
    let set_position_reference = use_callback((), move |node: Option<Reference>| {
        position_reference.set(node.clone());
        place_reference(node);
    });
    let set_floating = use_callback((), move |node: Option<Element>| {
        if refs.floating.with(|known| *known != node) {
            refs.floating.set(node.clone());
            own_floating.set(node);
        }
    });

    let given_dom_reference = reference.as_ref().and_then(|reference| match reference {
        Reference::Element(element) => Some(element.clone()),
        Reference::Virtual(_) => None,
    });
    let (own, own_dom) = (own_reference.get(), own_dom_reference.get());
    let elements = Elements {
        reference: position_reference.get().or(reference).or(own),
        dom_reference: given_dom_reference.or(own_dom),
        floating: floating.or(own_floating.get()),
    };
    use_layout_effect(elements.dom_reference.clone(), with!((elements) move || {
        if elements.dom_reference.is_some() {
            refs.dom_reference.set(elements.dom_reference);
        }
    }));

    let mounted = use_ref(|| false);
    let newest_open = use_ref(|| open);
    let waiting = use_ref(|| false);
    use_layout_effect(Always, move || newest_open.set(open));
    let deps = (middleware.clone(), placement, strategy);
    let update = use_callback(deps, move |()| {
        let ready = refs.reference.with(Option::is_some) && refs.floating.with(Option::is_some);
        if !ready || waiting.replace(true) {
            return;
        }
        // The source measures in a promise: after everything that happens in this moment.
        let middleware = middleware.clone();
        view::queue_microtask(move || {
            waiting.set(false);
            if !mounted.get() {
                return;
            }
            let (Some(reference), Some(floating)) = (refs.reference.get(), refs.floating.get()) else { return };
            let at = compute_position(&reference, &floating, placement, strategy, &middleware);
            let is_positioned = newest_open.get() != Some(false);
            let now = Placed { x: at.x, y: at.y, placement: at.placement, data: at.data, is_positioned };
            view::flush_sync(|| placed.set(now));
        });
    });
    use_layout_effect(open, move || {
        if open == Some(false) && rx::untracked(|| placed.with(|placed| placed.is_positioned)) {
            placed.update(|placed| placed.is_positioned = false);
        }
    });
    let shared = use_ref(Shared::default);
    use_layout_effect((), move || {
        mounted.set(true);
        move || {
            mounted.set(false);
            // What a component kept rests in memory for a while after it is gone, and one element keeps its whole page.
            refs.reference.set(None);
            refs.floating.set(None);
            own_reference.set(None);
            own_dom_reference.set(None);
            own_floating.set(None);
            position_reference.set(None);
            shared.update(|shared| *shared = Shared::default());
        }
    });
    let deps = (elements.reference.clone(), elements.floating.clone(), update.clone(), while_mounted.is_some());
    use_layout_effect(deps, with!((elements, update) move || {
        if elements.reference.is_some() {
            refs.reference.set(elements.reference.clone());
        }
        if elements.floating.is_some() {
            refs.floating.set(elements.floating.clone());
        }
        let (Some(reference), Some(floating)) = (&elements.reference, &elements.floating) else { return None };
        match while_mounted {
            Some(how) => Some(auto_update(reference, Some(floating), how, move || update.run())),
            None => {
                update.run();
                None
            }
        }
    }));

    let bus = use_memo((), Bus::default);
    let change = use_latest(with!((bus) move |change: OpenChange| {
        shared.update(|shared| shared.open_event = change.event.clone().filter(|_| change.open));
        bus.tell(&change);
        if let Some(told) = &on_open_change {
            told.call(change);
        }
    }));
    let Placed { x, y, placement, data, is_positioned } = placed.get();
    let id = use_id();
    let result = Floating {
        x,
        y,
        placement,
        strategy,
        data,
        is_positioned,
        open: open.unwrap_or(false),
        set_reference,
        set_position_reference,
        set_floating,
        update,
        elements,
        refs,
        id,
        change,
        shared,
        bus,
    };
    use_layout_effect(Always, with!((result) move || shared.update(|shared| {
        shared.latest = Some((result.placement, result.elements));
        shared.open = result.open;
    })));
    result
}
