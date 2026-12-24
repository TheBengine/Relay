// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Toast.ts and features/ui/toast/index.ts

use host::http::with_relay_reason;
use ui_base::overlay::portal_host::active_portal_host;
use view::prelude::*;
use view::web::Document;

rx::store!(pub fn toasts() -> Toasts = Toasts::default(););

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastType {
    Success,
    Error,
    Info,
}

/// `ToastProps::new(ToastType::Info, tr!("..")).timeout(3000)`
#[derive(Clone, PartialEq)]
pub struct ToastProps {
    pub kind: ToastType,
    pub children: Node,
    pub timeout: Option<i32>,
    pub on_click: Option<Callback>,
    pub on_timeout: Option<Callback>,
    pub on_close: Option<Callback>,
}
impl ToastProps {
    pub fn new(kind: ToastType, children: impl IntoNode) -> Self {
        Self { kind, children: children.into_node(), timeout: None, on_click: None, on_timeout: None, on_close: None }
    }
    /// At least a second and a half, whatever is said here.
    pub fn timeout(mut self, ms: i32) -> Self {
        self.timeout = Some(ms);
        self
    }
    /// In place of closing it.
    pub fn on_click(mut self, run: impl Fn() + 'static) -> Self {
        self.on_click = Some(Callback::new(move |()| run()));
        self
    }
    /// In place of closing it.
    pub fn on_timeout(mut self, run: impl Fn() + 'static) -> Self {
        self.on_timeout = Some(Callback::new(move |()| run()));
        self
    }
    pub fn on_close(mut self, run: impl Fn() + 'static) -> Self {
        self.on_close = Some(Callback::new(move |()| run()));
        self
    }
}

#[derive(Clone, PartialEq)]
pub struct ToastEntry {
    pub id: Str,
    pub data: ToastProps,
    pub owner_document: Document,
}

#[derive(Default)]
pub struct Toasts {
    current: Obs<Option<ToastEntry>>,
}

impl Toasts {
    pub fn current(&self) -> Option<ToastEntry> {
        self.current.get()
    }

    /// Answers its id. The one before goes away.
    pub fn create_toast(&self, mut data: ToastProps) -> Str {
        thread_local! { static COUNTER: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
        COUNTER.set(COUNTER.get() + 1);
        let id: Str = format!("toast{}", COUNTER.get()).into();
        if let (ToastType::Error, Node::Text(text)) = (data.kind, &data.children) {
            data.children = Node::Text(with_relay_reason(text.clone()));
        }
        let owner_document = rx::untracked(active_portal_host).and_then(|host| host.owner_document()).unwrap_or_else(dom::document);
        self.current.set(Some(ToastEntry { id: id.clone(), data, owner_document }));
        id
    }

    pub fn destroy_toast(&self, id: &str) {
        if self.current.with(|current| current.as_ref().is_some_and(|toast| toast.id == *id)) {
            self.current.set(None);
        }
    }

    pub fn success(&self, message: impl Into<Str>) -> Str {
        self.create_toast(ToastProps::new(ToastType::Success, message.into()).timeout(3000))
    }

    pub fn error(&self, message: impl Into<Str>) -> Str {
        self.create_toast(ToastProps::new(ToastType::Error, message.into()).timeout(5000))
    }
}
