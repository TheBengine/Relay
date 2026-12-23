// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popout_window/PopoutWindow.tsx

use super::popout_window_document::{mount_mirrored_document, StylesheetExclude};
use super::{MirroredDocumentPortal, MirroredDocumentTarget, PopoutTitlebar};
use css::PopoutWindow as styles;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web::{Document, Window};

const PAGE_HIDE_POLL_MS: i32 = 50;
const PAGE_HIDE_SETTLE_MS: f64 = 2000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PopoutWindowCloseReason {
    Closed,
    /// The browser did not open it.
    Blocked,
    /// It went to another page, and was closed for that.
    Replaced,
}

fn is_closed(window: &Window) -> bool {
    window.closed().unwrap_or(true)
}

fn is_document_replaced(window: &Window, mounted: &Document) -> bool {
    // Asking a window that went to another site throws, which `window.document()` would not survive.
    js_sys::Reflect::get(window, &"document".into()).map_or(true, |document| !js_sys::Object::is(&document, mounted))
}

fn now() -> f64 {
    dom::window().performance().map_or(0.0, |clock| clock.now())
}

/// Watches whether the window goes away.
struct Watch {
    window: Window,
    document: Document,
    generation: u32,
    on_closed: Ref<Callback<(u32, PopoutWindowCloseReason)>>,
    is_active: Cell<bool>,
    timer: RefCell<Option<Timer>>,
}

impl Watch {
    fn settle_after(self: &Rc<Self>, ms: i32, started_at: f64) {
        let this = Rc::downgrade(self);
        let timer = Timer::after(ms, move || {
            if let Some(this) = this.upgrade() {
                this.settle(started_at);
            }
        });
        crate::utils::later::later(self.timer.replace(Some(timer)));
    }

    fn settle(self: &Rc<Self>, started_at: f64) {
        crate::utils::later::later(self.timer.take());
        if !self.is_active.get() {
            return;
        }
        let is_there = !is_closed(&self.window) && !is_document_replaced(&self.window, &self.document);
        if is_there && now() - started_at < PAGE_HIDE_SETTLE_MS {
            return self.settle_after(PAGE_HIDE_POLL_MS, started_at);
        }
        self.is_active.set(false);
        let reason = if is_closed(&self.window) {
            PopoutWindowCloseReason::Closed
        } else {
            web::console::warn_1(&"Popout window document was replaced".into());
            let _ = self.window.close();
            PopoutWindowCloseReason::Replaced
        };
        self.on_closed.get().call((self.generation, reason));
    }
}

/// Opens a window while it stands in the tree and draws `children` there. Another `window_generation` opens it anew.
#[component]
pub fn PopoutWindow(
    /// The window's name: one that is open under this name is used again.
    window_key: Str,
    window_generation: u32,
    title: Str,
    #[default(true)] show_titlebar_title: bool,
    width: u32,
    height: u32,
    is_always_on_top: bool,
    on_toggle_always_on_top: Option<Callback>,
    on_restore: Option<Callback>,
    /// With the generation. It is to be taken out of the tree then.
    on_closed: Callback<(u32, PopoutWindowCloseReason)>,
    on_window_opened: Option<Callback<(Window, u32)>>,
    /// One that was opened before, during the click, so that the browser allowed it.
    existing_window: Option<Window>,
    stylesheet_exclude: Option<StylesheetExclude>,
    children: Node,
) -> Node {
    let target = use_state(|| None::<MirroredDocumentTarget>);
    let on_closed_ref = use_ref(|| on_closed.clone());
    on_closed_ref.set(on_closed);
    let on_window_opened_ref = use_ref(|| None);
    on_window_opened_ref.set(on_window_opened);
    let initial = use_memo((), || (title.clone(), width, height, existing_window, stylesheet_exclude));

    use_effect((window_generation, window_key.clone()), move || {
        let (title, width, height, adopted, exclude) = initial;
        let window = adopted.filter(|window| !is_closed(window)).or_else(|| {
            let features = format!("popup=yes,width={width},height={height}");
            dom::window().open_with_url_and_target_and_features("", &window_key, &features).ok().flatten()
        });
        let mirrored = window.and_then(|window| {
            let _ = window.set_opener(&JsValue::NULL);
            let mirrored = mount_mirrored_document(&window, &title, exclude)?;
            Some((mirrored, window.document()?, window))
        });
        let Some((mirrored, document, window)) = mirrored else {
            web::console::warn_1(&format!("Failed to open popout window {window_key}").into());
            on_closed_ref.get().call((window_generation, PopoutWindowCloseReason::Blocked));
            return None;
        };
        let watch = Rc::new(Watch {
            window: window.clone(),
            document,
            generation: window_generation,
            on_closed: on_closed_ref,
            is_active: Cell::new(true),
            timer: RefCell::default(),
        });
        let page_hide = Listener::new(&window, "pagehide", with!((watch) move |_: web::Event| {
            if watch.is_active.get() && watch.timer.borrow().is_none() {
                watch.settle_after(0, now());
            }
        }));
        let _ = window.focus();
        if let Some(opened) = on_window_opened_ref.get() {
            opened.call((window.clone(), window_generation));
        }
        target.set(Some(MirroredDocumentTarget {
            child_window: window.clone(),
            container: mirrored.container.clone(),
        }));
        Some(move || {
            watch.is_active.set(false);
            watch.timer.take();
            drop(mirrored);
            drop(page_hide);
            if !is_closed(&window) {
                let _ = window.close();
            }
        })
    });
    let now = target.get();
    use_effect(
        (now.clone(), title.clone()),
        with!((now, title) move || {
            let window = now.map(|target| target.child_window).filter(|window| !is_closed(window));
            if let Some(document) = window.and_then(|window| window.document()) {
                document.set_title(&title);
            }
        }),
    );
    let Some(target) = now else { return Node::Empty };
    let titlebar = on_restore.is_some().then(|| jsx! {
        <PopoutTitlebar title={title} showTitle={show_titlebar_title} isAlwaysOnTop={is_always_on_top}
            onToggleAlwaysOnTop={on_toggle_always_on_top} onRestore={on_restore} />
    });
    jsx! {
        <MirroredDocumentPortal target={target}>
            {titlebar}
            <div className={styles::content} data-voice-popout-window="true" data-flx="voice.popout-window.content">
                {children}
            </div>
        </MirroredDocumentPortal>
    }
}
