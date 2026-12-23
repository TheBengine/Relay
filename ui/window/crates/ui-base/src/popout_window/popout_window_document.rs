// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popout_window/PopoutWindowDocument.ts
//
// Elements that another document makes are of its own classes. `recognise_other_documents` lets `dyn_into` know them
// all the same, from the first such document on.

use crate::theme::rem_from_px::clear_rem_scale;
use crate::utils::window_focus_interaction_guard::{
    UNFOCUSED_FULLY_INTERACTIVE_CLASS, WINDOW_FOCUSED_CLASS, WINDOW_FOCUS_ACTIVATION_GUARD_CLASS,
};
use css::PopoutWindow as styles;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::web::{CssStyleSheet, Document, Element, HtmlLinkElement, HtmlStyleElement, MutationObserverInit, Window};
use view::MutationWatch;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(module = "/src/popout_window/other_documents.js")]
extern "C" {
    fn recognise_other_documents();
}

const STYLESHEET_COPY_MAX: u32 = 256;
const THEME_ATTRIBUTE_COPY_MAX: u32 = 64;
const THEME_CLASS_COPY_MAX: usize = 128;
const MIRROR_NODE_ATTRIBUTE: &str = "data-popout-mirror";
const OWNED_ROOT_CLASSES: [&str; 3] =
    [WINDOW_FOCUSED_CLASS, WINDOW_FOCUS_ACTIVATION_GUARD_CLASS, UNFOCUSED_FULLY_INTERACTIVE_CLASS];

/// Style sheets for which it answers true are not taken over.
pub type StylesheetExclude = Callback<Element, bool>;

/// Keeps another document looking like ours until it is dropped.
pub struct MirroredDocument {
    pub container: HtmlElement,
    document: Document,
    _watches: [MutationWatch; 2],
}
impl Drop for MirroredDocument {
    fn drop(&mut self) {
        clear_rem_scale(Some(&self.document));
    }
}

struct Mirror {
    target: Document,
    exclude: Option<StylesheetExclude>,
    /// Ours and its copy.
    copies: RefCell<Vec<(web::Node, Element)>>,
}

impl Mirror {
    fn is_excluded(&self, node: &Element) -> bool {
        self.exclude.as_ref().is_some_and(|exclude| exclude.call(node.clone()))
    }

    fn append(&self, tag: &str) -> Option<Element> {
        let copy = self.target.create_element(tag).ok()?;
        let _ = copy.set_attribute(MIRROR_NODE_ATTRIBUTE, "");
        Some(copy)
    }

    fn add(&self, source: &web::Node, copy: &Element) {
        self.copies.borrow_mut().push((source.clone(), copy.clone()));
        if let Some(head) = self.target.head() {
            let _ = head.append_child(copy);
        }
    }

    fn remove(&self, source: &web::Node) {
        self.copies.borrow_mut().retain(|(known, copy)| {
            if known == source {
                copy.remove();
            }
            known != source
        });
    }

    fn copy(self: &Rc<Self>, node: &web::Node) {
        if let Some(link) = node.dyn_ref::<HtmlLinkElement>().filter(|link| link.rel() == "stylesheet") {
            self.copy_link(link);
        } else if let Some(style) = node.dyn_ref::<HtmlStyleElement>() {
            if let Some(copy) = self.append("style") {
                copy.set_text_content(style.text_content().as_deref());
                self.add(style, &copy);
            }
        }
    }

    fn copy_link(self: &Rc<Self>, source: &HtmlLinkElement) {
        let Some(copy) = self.append("link") else { return };
        let link: &HtmlLinkElement = copy.unchecked_ref();
        link.set_rel("stylesheet");
        link.set_href(&source.href());
        if !source.media().is_empty() {
            link.set_media(&source.media());
        }
        // A sheet the other window may not load: its rules are written there instead.
        let (this, from) = (Rc::downgrade(self), source.clone());
        Listener::new(&copy, "error", move |_: web::Event| {
            let Some(this) = this.upgrade() else { return };
            this.remove(&from);
            match (rules_of(&from), this.append("style")) {
                (Some(rules), Some(style)) => {
                    style.set_text_content(Some(&rules));
                    this.add(&from, &style);
                }
                _ => web::console::warn_1(&format!("Failed to inline popout stylesheet: {}", from.href()).into()),
            }
        })
        .forever();
        self.add(source, &copy);
    }

    fn changed(self: &Rc<Self>, change: &web::MutationRecord) {
        let target = change.target();
        let style = target
            .as_ref()
            .and_then(|target| target.dyn_ref::<HtmlStyleElement>().cloned())
            .or_else(|| target?.parent_element()?.dyn_into().ok().filter(|_| change.type_() == "characterData"));
        if let Some(style) = style {
            if self.is_excluded(&style) {
                self.remove(&style);
            } else {
                let copies = self.copies.borrow();
                if let Some((_, copy)) = copies.iter().find(|(source, _)| source.is_same_node(Some(&style))) {
                    copy.set_text_content(style.text_content().as_deref());
                }
            }
        }
        let nodes = |list: web::NodeList| (0..list.length()).filter_map(move |place| list.item(place));
        for node in nodes(change.added_nodes()) {
            if !node.dyn_ref::<Element>().is_some_and(|node| self.is_excluded(node)) {
                self.copy(&node);
            }
        }
        for node in nodes(change.removed_nodes()) {
            self.remove(&node);
        }
    }
}

fn rules_of(link: &HtmlLinkElement) -> Option<String> {
    let sheet: CssStyleSheet = link.sheet()?.unchecked_into();
    let rules = sheet.css_rules().ok()?;
    let texts: Vec<_> = (0..rules.length()).filter_map(|place| rules.item(place)).map(|rule| rule.css_text()).collect();
    Some(texts.join("\n"))
}

fn split_class_names(value: &str) -> impl Iterator<Item = &str> {
    value.split_whitespace().take(THEME_CLASS_COPY_MAX)
}

/// Our classes, and those the other window has by itself.
fn sync_root_class(source: &str, target: &Element) {
    let own = target.get_attribute("class").unwrap_or_default();
    let is_owned = |name: &&str| OWNED_ROOT_CLASSES.contains(name);
    let mut next: Vec<&str> = Vec::new();
    for name in split_class_names(source).filter(|name| !is_owned(name)).chain(split_class_names(&own).filter(is_owned)) {
        if !next.contains(&name) {
            next.push(name);
        }
    }
    let _ = if next.is_empty() { target.remove_attribute("class") } else { target.set_attribute("class", &next.join(" ")) };
}

fn sync_theme_attributes(target: &Document) {
    let (Some(source), Some(target)) = (dom::document().document_element(), target.document_element()) else { return };
    let mut seen = Vec::new();
    let attributes = source.attributes();
    for attribute in (0..attributes.length().min(THEME_ATTRIBUTE_COPY_MAX)).filter_map(|place| attributes.item(place)) {
        let name = attribute.name();
        if name == "class" {
            sync_root_class(&attribute.value(), &target);
        } else {
            let _ = target.set_attribute(&name, &attribute.value());
        }
        seen.push(name);
    }
    for name in target.get_attribute_names().iter().filter_map(|name| name.as_string()) {
        if seen.contains(&name) {
            continue;
        }
        if name == "class" {
            sync_root_class("", &target);
        } else {
            let _ = target.remove_attribute(&name);
        }
    }
    clear_rem_scale(target.owner_document().as_ref());
}

/// Empties the document of `target_window` and makes it look like ours: style
/// sheets, theme, and an element to draw into. All that follows our page until
/// the answer is dropped. `None` when the window has no page (any more).
pub fn mount_mirrored_document(
    target_window: &Window,
    title: &str,
    exclude: Option<StylesheetExclude>,
) -> Option<MirroredDocument> {
    recognise_other_documents();
    let source = dom::document();
    let target = target_window.document()?;
    let body = target.body()?;
    body.replace_children_with_node_0();
    if let Ok(old) = target.head()?.query_selector_all(&format!("[{MIRROR_NODE_ATTRIBUTE}]")) {
        (0..old.length()).filter_map(|place| old.item(place)).for_each(|node| node.unchecked_into::<Element>().remove());
    }
    target.set_title(title);
    sync_theme_attributes(&target);
    let _ = target.document_element()?.class_list().add_1(UNFOCUSED_FULLY_INTERACTIVE_CLASS);

    let mirror = Rc::new(Mirror { target: target.clone(), exclude, copies: RefCell::default() });
    if let Ok(sheets) = source.query_selector_all(r#"link[rel="stylesheet"], style"#) {
        for node in (0..sheets.length().min(STYLESHEET_COPY_MAX)).filter_map(|place| sheets.item(place)) {
            if !mirror.is_excluded(node.unchecked_ref()) {
                mirror.copy(&node);
            }
        }
    }
    let _ = body.style().set_property("margin", "0");
    let container: HtmlElement = target.create_element("div").ok()?.unchecked_into();
    container.set_class_name(styles::root);
    let _ = body.append_child(&container);

    let attributes = MutationObserverInit::new();
    attributes.set_attributes(true);
    let theme = MutationWatch::new(&source.document_element()?.into(), &attributes, with!((target) move |_| {
        sync_theme_attributes(&target);
    }));
    let inside = MutationObserverInit::new();
    inside.set_child_list(true);
    inside.set_subtree(true);
    inside.set_character_data(true);
    let sheets = MutationWatch::new(&source.head()?.into(), &inside, move |changes| {
        changes.iter().for_each(|change| mirror.changed(change));
    });
    Some(MirroredDocument { container, document: target, _watches: [theme, sheets] })
}
