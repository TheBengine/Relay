// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/MediaViewer.ts and ui/commands/MediaViewerCommands.ts

use crate::messaging::media_viewer_item_utils::MediaViewerItem;
use rx::Obs;
use state::{Channel, Message};
use std::rc::Rc;
use view::prelude::*;
use web::HtmlElement;

#[derive(Clone, Default, PartialEq)]
pub struct MediaViewerSource {
    pub message: Option<Rc<Message>>,
    pub source_channel: Option<Rc<Channel>>,
    /// The post of a forum that the pictures belong to.
    pub source_post: Option<Rc<Channel>>,
}

#[derive(Clone, PartialEq)]
pub struct OpenedMedia {
    pub items: Rc<[MediaViewerItem]>,
    pub source: MediaViewerSource,
    pub return_focus_target: Option<HtmlElement>,
}

rx::store!(pub fn media_viewer() -> MediaViewer = MediaViewer::default(););

/// The pictures shown large over the window.
#[derive(Default)]
pub struct MediaViewer {
    opened: Obs<Option<OpenedMedia>>,
    current_index: Obs<usize>,
}

fn focused_element() -> Option<HtmlElement> {
    let document = dom::document();
    let active = document.active_element()?;
    (document.body().as_deref() != Some(&active)).then(|| active.dyn_into().ok()).flatten()
}

impl MediaViewer {
    pub fn is_open(&self) -> bool {
        self.opened.with(Option::is_some)
    }
    pub fn opened(&self) -> Option<OpenedMedia> {
        self.opened.get()
    }
    pub fn current_index(&self) -> usize {
        self.current_index.get()
    }
    pub fn open(&self, items: Vec<MediaViewerItem>, current_index: usize, source: MediaViewerSource) {
        let opened = OpenedMedia { items: items.into(), source, return_focus_target: focused_element() };
        rx::batch(|| {
            self.opened.set(Some(opened));
            self.current_index.set(current_index);
        });
    }
    pub fn close(&self) {
        rx::batch(|| {
            self.opened.set(None);
            self.current_index.set(0);
        });
    }
    pub fn navigate(&self, index: usize) {
        let count = rx::untracked(|| self.opened.with(|opened| opened.as_ref().map_or(0, |opened| opened.items.len())));
        if index < count {
            self.current_index.set(index);
        }
    }
}
