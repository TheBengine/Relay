// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd-html5-backend 16: NativeTypes.ts, NativeDragSources/*.ts

use crate::dnd::dnd_core::{DragDropMonitor, DragSource, HandlerId, Item, ItemType};
use std::cell::RefCell;
use std::rc::Rc;
use view::web::{DataTransfer, File};

/// Item types of what comes from outside the page, or is dragged on it without
/// a source: files, links, marked text. Their item is a [`NativeItem`].
#[allow(non_snake_case)]
pub mod NativeTypes {
    use crate::dnd::dnd_core::ItemType;
    pub const FILE: ItemType = "__NATIVE_FILE__";
    pub const URL: ItemType = "__NATIVE_URL__";
    pub const TEXT: ItemType = "__NATIVE_TEXT__";
    pub const HTML: ItemType = "__NATIVE_HTML__";
}

/// In the order in which they are tried.
const TYPES: [(ItemType, &[&str]); 4] = [
    (NativeTypes::FILE, &["Files"]),
    (NativeTypes::HTML, &["Html", "text/html"]),
    (NativeTypes::URL, &["Url", "text/uri-list"]),
    (NativeTypes::TEXT, &["Text", "text/plain"]),
];

pub(super) fn is_native_type(item_type: Option<ItemType>) -> bool {
    TYPES.iter().any(|(native, _)| Some(*native) == item_type)
}

pub(super) fn match_native_item_type(transfer: Option<&DataTransfer>) -> Option<ItemType> {
    let types = transfer?.types();
    let has = |wanted: &&str| types.includes(&(*wanted).into(), 0);
    TYPES.iter().find(|(_, matches)| matches.iter().any(has)).map(|(native, _)| *native)
}

/// What is dragged when it is not one of the page's own sources. The browser
/// lets it be read only once it is dropped.
#[derive(Default)]
pub struct NativeItem {
    transfer: RefCell<Option<DataTransfer>>,
    files: RefCell<Vec<File>>,
}
impl NativeItem {
    pub fn data_transfer(&self) -> Option<DataTransfer> {
        self.transfer.borrow().clone()
    }
    pub fn files(&self) -> Vec<File> {
        self.files.borrow().clone()
    }
}

#[derive(Default)]
pub(super) struct NativeDragSource(Rc<NativeItem>);

impl NativeDragSource {
    pub fn load_data_transfer(&self, transfer: Option<DataTransfer>) {
        let Some(transfer) = transfer else { return };
        let files = transfer.files();
        let files = files.iter().flat_map(|list| (0..list.length()).filter_map(|n| list.item(n))).collect();
        self.0.files.replace(files);
        self.0.transfer.replace(Some(transfer));
    }
}
impl DragSource for NativeDragSource {
    fn begin_drag(&self, _: &DragDropMonitor, _: HandlerId) -> Option<Item> {
        Some(self.0.clone())
    }
    fn can_drag(&self, _: &DragDropMonitor, _: HandlerId) -> bool {
        true
    }
    fn is_dragging(&self, monitor: &DragDropMonitor, id: HandlerId) -> bool {
        monitor.get_source_id() == Some(id)
    }
    fn end_drag(&self, _: &DragDropMonitor, _: HandlerId) {}
}
