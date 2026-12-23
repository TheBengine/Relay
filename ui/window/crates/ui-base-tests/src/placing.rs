// SPDX-License-Identifier: AGPL-3.0-or-later

use js_sys::Reflect;
use ui_base::floating::*;
use view::prelude::*;
use wasm_bindgen::prelude::*;

pub fn page(name: &str) -> Option<Node> {
    let _ = name;
    None
}

/// The options of the JavaScript library as an object, `null` for a step that is left out.
struct Options(JsValue);
impl Options {
    fn at(&self, name: &str) -> Option<Options> {
        Reflect::get(&self.0, &name.into()).ok().filter(|value| !value.is_null() && !value.is_undefined()).map(Options)
    }
    fn number(&self, name: &str) -> Option<f64> {
        self.at(name)?.0.as_f64()
    }
    fn text(&self, name: &str) -> Option<String> {
        self.at(name)?.0.as_string()
    }
    fn is(&self, name: &str, otherwise: bool) -> bool {
        self.at(name).and_then(|value| value.0.as_bool()).unwrap_or(otherwise)
    }
    fn offset(&self) -> Offset {
        let part = |name| self.number(name).unwrap_or(0.0);
        Offset { main_axis: part("mainAxis"), cross_axis: part("crossAxis"), alignment_axis: self.number("alignmentAxis") }
    }
    fn overflow(&self) -> Overflow {
        let padding = self.at("padding").map_or(Sides::default(), |padding| match padding.0.as_f64() {
            Some(all) => all.into(),
            None => {
                let side = |name| padding.number(name).unwrap_or(0.0);
                Sides { top: side("top"), right: side("right"), bottom: side("bottom"), left: side("left") }
            }
        });
        let boundary = self.at("boundary").map_or(Boundary::default(), |boundary| match boundary.0.dyn_ref::<web::Element>() {
            Some(element) => element.into(),
            None => Boundary::Rect(boundary.rect()),
        });
        let root = match self.text("rootBoundary").as_deref() {
            Some("document") => RootBoundary::Document,
            Some("layoutViewport") => RootBoundary::LayoutViewport,
            _ => RootBoundary::Viewport,
        };
        Overflow { padding, boundary, root, alt_boundary: self.is("altBoundary", false) }
    }
    fn rect(&self) -> Rect {
        let part = |name| self.number(name).unwrap_or(0.0);
        Rect::new(part("x"), part("y"), part("width"), part("height"))
    }
}

fn steps(options: &Options) -> Vec<Middleware> {
    let mut steps = Vec::new();
    if let Some(given) = options.at("offset") {
        steps.push(given.offset().into());
    }
    let flip = options.at("flip").map(|given| {
        Middleware::from(Flip {
            overflow: given.overflow(),
            main_axis: given.is("mainAxis", true),
            cross_axis: match given.at("crossAxis").map(|cross| cross.0) {
                Some(cross) if cross == false => CrossAxis::Ignore,
                Some(cross) if cross == "alignment" => CrossAxis::Alignment,
                _ => CrossAxis::Check,
            },
            fallback_placements: given.at("fallbackPlacements").map(|list| {
                js_sys::Array::from(&list.0).iter().filter_map(|name| Placement::parse(&name.as_string()?)).collect()
            }),
            fallback_strategy: match given.text("fallbackStrategy").as_deref() {
                Some("initialPlacement") => FallbackStrategy::InitialPlacement,
                _ => FallbackStrategy::BestFit,
            },
            fallback_axis_side: match given.text("fallbackAxisSideDirection").as_deref() {
                Some("start") => Some(Align::Start),
                Some("end") => Some(Align::End),
                _ => None,
            },
            flip_alignment: given.is("flipAlignment", true),
        })
    });
    let shift = options.at("shift").map(|given| {
        Middleware::from(Shift {
            overflow: given.overflow(),
            main_axis: given.is("mainAxis", true),
            cross_axis: given.is("crossAxis", false),
            limit: given.at("limit").map(|limit| Limit {
                offset: limit.at("offset").map_or(Offset::default(), |offset| offset.offset()),
                main_axis: limit.is("mainAxis", true),
                cross_axis: limit.is("crossAxis", true),
            }),
        })
    });
    if options.is("shiftFirst", false) {
        steps.extend(shift.into_iter().chain(flip));
    } else {
        steps.extend(flip.into_iter().chain(shift));
    }
    if let Some(given) = options.at("size") {
        steps.push(size(given.overflow(), |state, room| {
            let style = state.floating.unchecked_ref::<HtmlElement>().style();
            let _ = style.set_property("max-width", &format!("{}px", room.width.max(20.0)));
            let _ = style.set_property("max-height", &format!("{}px", room.height.max(20.0)));
        }));
    }
    if let Some(given) = options.at("arrow") {
        let element = given.at("element").map(|element| element.0.unchecked_into::<HtmlElement>());
        steps.extend(element.map(|element| Arrow { element: element.into(), padding: given.overflow().padding }.into()));
    }
    if let Some(given) = options.at("hide") {
        steps.push(Middleware::Hide(given.overflow()));
    }
    steps
}

/// `[x, y, placement, shift x, shift y, arrow x, arrow y, arrow center offset, reference hidden, escaped]`
#[wasm_bindgen]
pub fn place(reference: JsValue, floating: web::Element, options: JsValue) -> js_sys::Array {
    let options = Options(options);
    let reference = match reference.dyn_into::<web::Element>() {
        Ok(element) => Reference::Element(element),
        Err(place) => {
            let place = Options(place);
            let context = place.at("contextElement").map(|element| element.0.unchecked_into());
            VirtualElement::new(context.as_ref(), move || place.at("rect").map_or(Rect::default(), |rect| rect.rect())).into()
        }
    };
    let placement = options.text("placement").and_then(|name| Placement::parse(&name)).unwrap_or(Placement::BOTTOM);
    let strategy = if options.text("strategy").as_deref() == Some("fixed") { Strategy::Fixed } else { Strategy::Absolute };
    let at = compute_position(&reference, &floating, placement, strategy, &steps(&options));
    let number = |number: Option<f64>| number.map_or(JsValue::NULL, JsValue::from);
    let (shift, arrow) = (at.data.shift, at.data.arrow);
    [
        at.x.into(),
        at.y.into(),
        at.placement.as_str().into(),
        number(shift.map(|shift| shift.x)),
        number(shift.map(|shift| shift.y)),
        number(arrow.and_then(|arrow| arrow.x)),
        number(arrow.and_then(|arrow| arrow.y)),
        number(arrow.map(|arrow| arrow.center_offset)),
        at.data.hide.reference_hidden.into(),
        at.data.hide.escaped.into(),
    ]
    .iter()
    .collect()
}
