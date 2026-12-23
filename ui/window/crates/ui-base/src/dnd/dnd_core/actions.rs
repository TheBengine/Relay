// SPDX-License-Identifier: AGPL-3.0-or-later
// From dnd-core 16: actions/dragDrop/*.ts

use super::monitor::DragDropMonitor;
use super::store::Action;
use super::{DropResult, HandlerId, Outcome, Violation, XYCoord};

/// What a backend reports. `use_drag_drop_manager().get_actions().end_drag()` calls a drag off.
#[derive(Clone)]
pub struct DragDropActions(pub(super) DragDropMonitor);

pub struct BeginDragOptions<'a> {
    /// Whether the source itself already shows that it is dragged.
    pub publish_source: bool,
    pub client_offset: Option<XYCoord>,
    /// Must be there when `client_offset` is.
    pub get_source_client_offset: Option<&'a dyn Fn(HandlerId) -> Option<XYCoord>>,
}
impl Default for BeginDragOptions<'_> {
    fn default() -> Self {
        Self { publish_source: true, client_offset: None, get_source_client_offset: None }
    }
}

fn invariant(holds: bool, or: &'static str) -> Outcome {
    if holds { Ok(()) } else { Err(Violation(or)) }
}

impl DragDropActions {
    /// Begins with the last of `source_ids` that may be dragged; without one nothing begins.
    pub fn begin_drag(&self, source_ids: &[HandlerId], options: BeginDragOptions) -> Outcome {
        let DragDropMonitor { store, registry } = &self.0;
        let BeginDragOptions { publish_source, client_offset, get_source_client_offset } = options;
        store.dispatch(Action::InitCoords { client_offset, source_client_offset: None });

        invariant(!self.0.is_dragging(), "Cannot call beginDrag while dragging.")?;
        let known = source_ids.iter().all(|id| registry.get_source(*id, false).is_some());
        invariant(known, "Expected sourceIds to be registered.")?;

        let Some(source_id) = source_ids.iter().rev().copied().find(|id| self.0.can_drag_source(Some(*id))) else {
            store.dispatch(Action::InitCoords { client_offset: None, source_client_offset: None });
            return Ok(());
        };
        let mut source_client_offset = None;
        if client_offset.is_some() {
            let get = get_source_client_offset.ok_or(Violation("getSourceClientOffset must be defined"))?;
            source_client_offset = get(source_id);
        }
        store.dispatch(Action::InitCoords { client_offset, source_client_offset });

        let source = registry.get_source(source_id, false).ok_or(Violation("Expected an existing source."))?;
        let Some(item) = source.begin_drag(&self.0, source_id) else { return Ok(()) };
        registry.pin_source(source_id)?;
        let item_type = registry.get_source_type(source_id).ok_or(Violation("Expected an existing source."))?;
        store.dispatch(Action::BeginDrag {
            item_type,
            item,
            source_id,
            client_offset,
            source_client_offset,
            is_source_public: publish_source,
        });
        Ok(())
    }

    pub fn publish_drag_source(&self) {
        if self.0.is_dragging() {
            self.0.store.dispatch(Action::PublishDragSource);
        }
    }

    /// `target_ids`: what the pointer is over, outermost first.
    pub fn hover(&self, target_ids: &[HandlerId], client_offset: Option<XYCoord>) -> Outcome {
        let DragDropMonitor { store, registry } = &self.0;
        let dragged = self.0.get_item_type();
        let mut target_ids = target_ids.to_vec();
        target_ids.retain(|id| registry.target_accepts(*id, dragged));

        invariant(self.0.is_dragging(), "Cannot call hover while not dragging.")?;
        invariant(!self.0.did_drop(), "Cannot call hover after drop.")?;
        for (place, id) in target_ids.iter().enumerate() {
            let last = target_ids.iter().rposition(|other| other == id);
            invariant(last == Some(place), "Expected targetIds to be unique in the passed array.")?;
        }
        for id in &target_ids {
            let target = registry.get_target(*id).ok_or(Violation("Expected targetIds to be registered."))?;
            target.hover(&self.0, *id);
        }
        store.dispatch(Action::Hover { target_ids, client_offset });
        Ok(())
    }

    /// Asks the targets under the pointer, innermost first.
    pub fn drop(&self, drop_effect: Option<&'static str>) -> Outcome {
        let DragDropMonitor { store, registry } = &self.0;
        invariant(self.0.is_dragging(), "Cannot call drop while not dragging.")?;
        invariant(!self.0.did_drop(), "Cannot call drop twice during one drag operation.")?;
        let mut target_ids = self.0.get_target_ids();
        target_ids.retain(|id| self.0.can_drop_on_target(Some(*id)));
        for (place, id) in target_ids.iter().rev().enumerate() {
            let answer = registry.get_target(*id).and_then(|target| target.dropped(&self.0, *id));
            let result = match answer {
                Some(value) => DropResult { drop_effect, value: Some(value) },
                None if place == 0 => DropResult { drop_effect, value: None },
                // Silent about it: what the target inside said stands.
                None => {
                    let inner = self.0.get_drop_result().unwrap_or_default();
                    DropResult { drop_effect: inner.drop_effect.or(drop_effect), value: inner.value }
                }
            };
            store.dispatch(Action::Drop { result });
        }
        Ok(())
    }

    pub fn end_drag(&self) -> Outcome {
        let DragDropMonitor { store, registry } = &self.0;
        invariant(self.0.is_dragging(), "Cannot call endDrag while not dragging.")?;
        if let Some(source_id) = self.0.get_source_id() {
            let source = registry.get_source(source_id, true).ok_or(Violation("Expected an existing source."))?;
            source.end_drag(&self.0, source_id);
            registry.unpin_source()?;
        }
        store.dispatch(Action::EndDrag);
        Ok(())
    }
}
