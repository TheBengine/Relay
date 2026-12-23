// SPDX-License-Identifier: AGPL-3.0-or-later

//! New elements, each made in one call into the browser. Texts it has seen before (names, classes, icons' paths) are
//! kept there under a number, and what elements have in common is copied from one made earlier: `cloneNode` is several
//! times quicker than writing the same attributes again.

use crate::attrs::Attr;
use crate::text::Str;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::Element;

#[wasm_bindgen(inline_js = r#"
let texts = [], models = [];
export function keep_text(text) { return texts.push(text) - 1; }
export function forget_all() { texts = []; models = []; }
function write(node, pairs, from) {
	for (let i = from; i < pairs.length; i += 2) {
		try { node.setAttribute(texts[pairs[i]], texts[pairs[i + 1]]); } catch { console.error(`view: "${texts[pairs[i]]}" is no attribute name`); }
	}
}
export function keep_model(tag, svg, pairs) {
	const node = svg ? document.createElementNS('http://www.w3.org/2000/svg', texts[tag]) : document.createElement(texts[tag]);
	write(node, pairs, 0);
	return models.push(node) - 1;
}
export function make(model, id, pairs) {
	const node = models[model].cloneNode(false);
	write(node, pairs, 0);
	if (id) node.__rw = id;
	return node;
}
export function text_into(host, before, text) { const node = document.createTextNode(text); host.insertBefore(node, before ?? null); return node; }
"#)]
extern "C" {
    fn keep_text(text: &str) -> u32;
    fn forget_all();
    fn keep_model(tag: u32, svg: bool, pairs: &[u32]) -> u32;
    fn make(model: u32, id: u32, pairs: &[u32]) -> Element;
    pub fn text_into(host: &web_sys::Node, before: Option<&web_sys::Node>, text: &str) -> web_sys::Text;
}

/// Then all is forgotten and begins anew; an ordinary day stays far below.
const MOST_TEXTS: u32 = 20_000;

#[derive(Default)]
struct Known {
    /// Literals by where they lie: no need to read them.
    literals: FxHashMap<(usize, usize), u32>,
    texts: FxHashMap<Rc<str>, u32>,
    models: FxHashMap<Model, u32>,
    count: u32,
    /// Filled for each element, kept for their room.
    common: Vec<u32>,
    own: Vec<u32>,
}

#[derive(PartialEq, Eq, Hash)]
struct Model {
    tag: u32,
    svg: bool,
    pairs: Box<[u32]>,
}

thread_local! {
    static KNOWN: RefCell<Known> = RefCell::default();
}

impl Known {
    fn literal(&mut self, text: &'static str) -> u32 {
        *self.literals.entry((text.as_ptr() as usize, text.len())).or_insert_with(|| {
            self.count += 1;
            keep_text(text)
        })
    }
    fn number(&mut self, text: &Str) -> u32 {
        match text {
            Str::Static(text) => self.literal(text),
            Str::Shared(text) => {
                if let Some(number) = self.texts.get(&**text) {
                    return *number;
                }
                self.count += 1;
                let number = keep_text(text);
                self.texts.insert(text.clone(), number);
                number
            }
        }
    }
}

/// A copy of these would load something, or does not have all of the first one.
fn is_copied(tag: &str) -> bool {
    !matches!(
        tag,
        "img" | "video" | "audio" | "source" | "track" | "iframe" | "embed" | "object" | "script" | "link" | "style" | "input" | "textarea"
            | "select" | "option" | "canvas" | "template"
    )
}

/// Makes the element with the `plain` attributes; `id` as with [`crate::dom::tag`], 0 for none.
pub(crate) fn element<'a>(tag: &'static str, svg: bool, id: u32, plain: impl Iterator<Item = (&'a Str, &'a Attr)>) -> Element {
    KNOWN.with_borrow_mut(|known| {
        if known.count > MOST_TEXTS {
            *known = Known::default();
            forget_all();
        }
        let tag_number = known.literal(tag);
        let is_copied = is_copied(tag);
        let (mut common, mut own) = (std::mem::take(&mut known.common), std::mem::take(&mut known.own));
        common.clear();
        own.clear();
        for (name, value) in plain {
            let is_common = is_copied && (matches!(value, Attr::Bool(_) | Attr::Text(Str::Static(_))) || &**name == "class");
            let value = match value {
                Attr::Text(text) => known.number(text),
                Attr::Bool(true) if crate::instance::is_switch(name) => known.literal(""),
                Attr::Bool(false) if crate::instance::is_switch(name) => continue,
                Attr::Bool(value) => known.literal(if *value { "true" } else { "false" }),
                _ => continue,
            };
            let pair = [known.number(name), value];
            if is_common { &mut common } else { &mut own }.extend(pair);
        }
        let model = Model { tag: tag_number, svg, pairs: common.as_slice().into() };
        let model = *known.models.entry(model).or_insert_with_key(|model| {
            known.count += 1;
            keep_model(model.tag, svg, &model.pairs)
        });
        let made = make(model, id, &own);
        (known.common, known.own) = (common, own);
        made
    })
}
