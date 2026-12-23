// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/ModalUtils.ts

use crate::commands::modal_commands;
use crate::state::{layer_manager, modals, LayerType};
use crate::utils::modal_stack_context::MODAL_STACK_CONTEXT;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui_base::overlay::use_portal_host;
use view::prelude::*;
use view::web::{Document, Element};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ModalSize {
    #[default]
    Medium,
    Small,
    Large,
    Xlarge,
    Fullscreen,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LabelSource {
    Header,
    ScreenReader,
}

/// What a window tells its parts.
#[derive(Clone, PartialEq)]
pub struct ModalContextValue {
    pub base_label_id: Str,
    pub(crate) labels: State<Vec<(LabelSource, Str)>>,
    /// Closes the window these parts stand in, also when another one lies over it.
    pub pop_owning_modal: Callback,
}
impl ModalContextValue {
    pub fn default_label_id(&self, source: LabelSource) -> Str {
        let source = if source == LabelSource::Header { "header" } else { "screen-reader" };
        format!("{}-{source}", self.base_label_id).into()
    }
    pub fn register_label(&self, source: LabelSource, id: Str) {
        self.labels.update(|labels| match labels.iter_mut().find(|(known, _)| *known == source) {
            Some(label) => label.1 = id,
            None => labels.push((source, id)),
        });
    }
}

#[derive(Default)]
struct Press {
    target: RefCell<Option<web::Node>>,
    is_repeat: Cell<bool>,
    is_target_detached: Cell<bool>,
}

/// Whether a click on the backdrop belongs to something before it: the second of a double click, or
/// one that began on something that is gone.
fn use_backdrop_activation(document: &Document) -> impl Fn() -> bool + Clone {
    let press = use_memo((), Rc::<Press>::default);
    let watched = document.clone();
    use_effect(document.clone(), with!((press) move || {
        let mut heard = Vec::new();
        for kind in ["pointerdown", "mousedown", "touchstart"] {
            heard.push(Listener::with(&watched, kind, Listen::CAPTURE, with!((press) move |event: web::Event| {
                press.target.replace(event.target().map(JsCast::unchecked_into));
            })));
        }
        heard.push(Listener::with(&watched, "click", Listen::CAPTURE, move |event: web::MouseEvent| {
            press.is_repeat.set(event.detail() > 1);
            let clicked: Option<web::Node> = event.target().map(JsCast::unchecked_into);
            let pressed = press.target.take();
            press.is_target_detached.set(pressed.zip(clicked).is_some_and(|(pressed, clicked)| !clicked.contains(Some(&pressed))));
        }));
        heard
    }));
    move || press.is_repeat.get() || press.is_target_detached.get()
}

/// Usable while a window is open although they stand outside of it.
pub fn modal_focus_inside_elements(document: &Document) -> Vec<Element> {
    const INSIDE: &str = "[data-popouts-root], [data-media-viewer-portal-root], [data-floating-ui-portal], \
        [data-quick-css-panel], [data-native-titlebar], [data-neko-sprite]";
    let Ok(found) = document.query_selector_all(INSIDE) else { return Vec::new() };
    (0..found.length()).filter_map(|at| found.item(at)).map(JsCast::unchecked_into).collect()
}

pub fn use_pop_owning_modal() -> Callback {
    let place = use_context(&MODAL_STACK_CONTEXT);
    let document = use_portal_host().and_then(|host| host.owner_document()).unwrap_or_else(dom::document);
    let key = use_ref(|| None::<Str>);
    use_layout_effect((document.clone(), place.clone()), move || {
        let found = place.is_stacked.then(|| rx::untracked(|| modals().key_at_stack_index(place.stack_index, &document)));
        if let Some(found) = found.flatten() {
            key.set(Some(found));
        }
    });
    use_callback((), move |()| match key.get() {
        Some(key) => modal_commands::pop_with_key(&key),
        None => modal_commands::pop(),
    })
}

pub struct ModalLogic<L> {
    pub context: ModalContextValue,
    pub handle_close: Callback,
    pub is_click_left_over: L,
}

pub fn use_modal_logic(on_close: Option<Callback>, document: &Document) -> ModalLogic<impl Fn() -> bool + Clone> {
    let base_label_id = use_id();
    let modal_key = use_id();
    let labels = use_state(Vec::new);
    let pop_owning_modal = use_pop_owning_modal();
    let is_click_left_over = use_backdrop_activation(document);
    let handle_close = use_callback((on_close.clone(), pop_owning_modal.clone()), with!((pop_owning_modal) move |()| {
        on_close.as_ref().unwrap_or(&pop_owning_modal).run()
    }));
    let owner = document.clone();
    use_effect((handle_close.clone(), document.clone()), with!((handle_close) move || {
        layer_manager().add_layer(LayerType::Modal, modal_key.clone(), Some(handle_close), Some(owner));
        move || layer_manager().remove_layer(LayerType::Modal, &modal_key)
    }));
    ModalLogic { context: ModalContextValue { base_label_id, labels, pop_owning_modal }, handle_close, is_click_left_over }
}
