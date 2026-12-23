// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd-accessible-backend 2.1: DropTargetNavigator.js, util/FocusManager.js

use super::drag_announcer::announce_hover;
use super::{get_node_client_offset, key_of, stop_event, Inner};
use crate::dnd::dnd_core::{report, HandlerId, Outcome};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::{Rc, Weak};
use view::prelude::*;
use view::web::{Element, Node};

/// The arrow keys go from target to target while something is dragged.
pub(super) struct DropTargetNavigator {
    backend: Weak<Inner>,
    current_hovered: RefCell<Element>,
    drag_node: Element,
    keys: RefCell<Option<Listener>>,
}

impl DropTargetNavigator {
    pub fn new(source: &Element, backend: &Rc<Inner>) -> Rc<Self> {
        let navigator = Rc::new(Self {
            backend: Rc::downgrade(backend),
            current_hovered: RefCell::new(source.clone()),
            drag_node: source.clone(),
            keys: RefCell::default(),
        });
        let this = Rc::downgrade(&navigator);
        let keys = Listener::with(&dom::window(), "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
            if let Some(this) = this.upgrade() {
                report(this.handle_key_down(&event));
            }
        });
        navigator.keys.replace(Some(keys));
        navigator
    }

    /// Also when it was over before: the focus goes back to what was dragged.
    pub fn disconnect(&self) {
        self.keys.take();
        focus(&self.drag_node);
    }

    fn handle_key_down(&self, event: &web::KeyboardEvent) -> Outcome {
        let next = match key_of(event).as_str() {
            "ArrowUp" => Self::previous_target,
            "ArrowDown" => Self::next_target,
            _ => return Ok(()),
        };
        stop_event(event);
        let Some(backend) = self.backend.upgrade() else { return Ok(()) };
        let Some(node) = next(self, &backend) else { return Ok(()) };
        self.hover_node(&backend, &node)
    }

    fn hover_node(&self, backend: &Inner, node: &Element) -> Outcome {
        let target = backend.target_nodes.borrow().iter().find(|(_, known)| known == node).map(|(id, _)| *id);
        let Some(target) = target else { return Ok(()) };
        backend.actions.hover(&[target], Some(get_node_client_offset(node)))?;
        self.current_hovered.replace(node.clone());
        if let Some(previewer) = &backend.previewer {
            previewer.render(&backend.monitor);
        }
        announce_hover(node, &target.to_string());
        focus(node);
        Ok(())
    }

    fn next_target(&self, backend: &Inner) -> Option<Element> {
        let from = self.current_hovered.borrow().clone();
        let after = Node::DOCUMENT_POSITION_FOLLOWING | Node::DOCUMENT_POSITION_CONTAINED_BY;
        viable_targets(backend).into_iter().find(|node| from.compare_document_position(node) & after != 0)
    }

    fn previous_target(&self, backend: &Inner) -> Option<Element> {
        let from = self.current_hovered.borrow().clone();
        // Also a target inside this one, as in the source.
        let before = Node::DOCUMENT_POSITION_PRECEDING | Node::DOCUMENT_POSITION_CONTAINED_BY;
        viable_targets(backend).into_iter().rev().find(|node| from.compare_document_position(node) & before != 0)
    }
}

/// The targets that take what is dragged, as they stand on the page.
fn viable_targets(backend: &Inner) -> Vec<Element> {
    let all: Vec<(HandlerId, Element)> = backend.target_nodes.borrow().clone();
    let dragging = backend.monitor.is_dragging();
    let (mut shown, hidden): (Vec<_>, Vec<_>) = all
        .into_iter()
        .filter(|(id, _)| !dragging || backend.monitor.can_drop_on_target(Some(*id)))
        .map(|(_, node)| node)
        .partition(|node| node.is_connected());
    shown.sort_by(|a, b| match a.compare_document_position(b) {
        position if position & Node::DOCUMENT_POSITION_FOLLOWING != 0 => Ordering::Less,
        position if position & Node::DOCUMENT_POSITION_PRECEDING != 0 => Ordering::Greater,
        _ => Ordering::Equal,
    });
    // Between those off the page there is no order.
    shown.extend(hidden);
    shown
}

fn focus(node: &Element) {
    if let Some(node) = node.dyn_ref::<HtmlElement>() {
        let _ = node.focus();
    }
}
