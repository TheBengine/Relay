// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/BootReveal.ts and registerBootFrameComposer of BootDomFrame.ts

//! While the picture of the last screen lies over the window, what can wait does.

use editor::composer::composer_handle::ComposerHandle;
use editor::composer::composer_offsets::select_composer_range;
use editor::core::commands::KEY_ENTER;
use editor::core::update::UpdateOptions;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::web;

type Task = Box<dyn FnOnce()>;

thread_local! {
    static HELD: Cell<bool> = Cell::new(restored_boot_expected());
    static TASKS: RefCell<Vec<Task>> = const { RefCell::new(Vec::new()) };
    static COMPOSER: RefCell<Option<FrameComposer>> = const { RefCell::new(None) };
}

#[cfg(target_arch = "wasm32")]
fn restored_boot_expected() -> bool {
    let root = view::dom::document().document_element();
    root.is_some_and(|root| root.get_attribute("data-boot-state").as_deref() == Some("expected"))
}
#[cfg(not(target_arch = "wasm32"))]
fn restored_boot_expected() -> bool {
    false
}

pub fn is_boot_reveal_held() -> bool {
    HELD.get()
}

/// Runs it at once, or as soon as the live window shows.
pub fn after_boot_reveal(task: Task) {
    if HELD.get() {
        TASKS.with_borrow_mut(|tasks| tasks.push(task));
    } else {
        task();
    }
}

pub fn release_boot_reveal() {
    if !HELD.replace(false) {
        return;
    }
    let tasks = TASKS.take();
    if !tasks.is_empty() {
        view::spawn(async move {
            host::timers::sleep(0.0).await;
            tasks.into_iter().for_each(|task| task());
        });
    }
}

/// The text field of the channel that is open, for what was written on the picture of the last screen.
#[derive(Clone)]
pub struct FrameComposer {
    pub handle: Rc<dyn Fn() -> Option<ComposerHandle>>,
    /// Makes the text the draft.
    pub adopt: Rc<dyn Fn(&str)>,
}

/// Until the answer is dropped.
#[must_use]
pub struct ComposerRegistration(Rc<dyn Fn(&str)>);
impl Drop for ComposerRegistration {
    fn drop(&mut self) {
        let is_mine = COMPOSER.with_borrow(|now| now.as_ref().is_some_and(|now| Rc::ptr_eq(&now.adopt, &self.0)));
        if is_mine {
            COMPOSER.take();
        }
    }
}

pub fn register_frame_composer(composer: FrameComposer) -> ComposerRegistration {
    let registration = ComposerRegistration(composer.adopt.clone());
    COMPOSER.replace(Some(composer));
    registration
}

pub fn frame_composer() -> Option<FrameComposer> {
    COMPOSER.with_borrow(Clone::clone)
}

impl FrameComposer {
    pub fn text(&self) -> Option<String> {
        Some((self.handle)()?.projection().display.to_string())
    }
    pub fn root(&self) -> Option<web::HtmlElement> {
        (self.handle)()?.editor().root_element()
    }
    /// `selection`: puts the cursor there, when the field was written in.
    pub fn apply(&self, text: &str, selection: Option<(i32, i32)>) {
        let Some(handle) = (self.handle)() else { return };
        view::flush_sync(|| {
            (self.adopt)(text);
            if self.text().as_deref() != Some(text) {
                handle.hydrate(text.into(), Vec::new());
            }
        });
        if let Some((anchor, focus)) = selection {
            handle.focus();
            handle.editor().update_with(UpdateOptions::discrete(), move || select_composer_range(anchor, focus));
        }
    }
    pub fn send(&self, enter: web::KeyboardEvent) {
        if let Some(handle) = (self.handle)() {
            view::flush_sync(|| handle.editor().dispatch(KEY_ENTER, Some(enter)));
        }
    }
}
