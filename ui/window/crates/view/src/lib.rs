// SPDX-License-Identifier: AGPL-3.0-or-later

//! What React is to the TypeScript window: components, hooks, `jsx!`, events.
//!
//! It keeps React's rules on purpose (matching children by key and place, the
//! order of effects, events through portals, inputs that show their given
//! value), so that a component can be carried over line by line. Components
//! also follow every `rx` value they read, like MobX's `observer`.
//! `docs/PORTING.md` shows how each React idiom is written here.

mod attrs;
mod browser;
mod callback;
mod context;
pub mod dom;
mod events;
mod handle;
mod hooks;
mod instance;
mod make;
mod node;
mod schedule;
mod takes;
mod text;

pub use attrs::{px, Attr, Attrs, ElementRef, Handler, IntoAttr, IntoClass, IntoHandler, IntoRef, RefTarget, Style};
pub use browser::*;
pub use callback::{Callback, IntoProp, LazyText};
pub use context::Context;
pub use events::*;
pub use hooks::*;
pub use instance::Root;
pub use node::*;
pub use schedule::{before_changes, flush, flush_sync, flush_with_effects};
pub use takes::TakesAttrs;
pub use text::Str;
pub use view_macro::{component, jsx};
pub use wasm_bindgen_futures::spawn_local as spawn;

pub use {js_sys, rx, wasm_bindgen, web_sys, web_sys as web};

/// Compares two props that may or may not know `==`: those that do not are taken as different.
#[doc(hidden)]
pub mod same {
    pub struct Pair<'a, T>(pub &'a T, pub &'a T);
    pub trait Known {
        fn same(&self) -> bool;
    }
    pub trait Unknown {
        fn same(&self) -> bool;
    }
    impl<T: PartialEq> Known for &Pair<'_, T> {
        fn same(&self) -> bool {
            self.0 == self.1
        }
    }
    impl<T> Unknown for Pair<'_, T> {
        fn same(&self) -> bool {
            false
        }
    }
}

pub mod prelude {
    pub use crate::{
        component, cx, dom, jsx, portal, px, style, use_callback, use_computed, use_context, use_effect, use_id,
        use_insertion_effect,
        use_latest, use_layout_effect, use_memo, use_ref, use_state, web, with, Always, Attrs, Callback, Cleanup,
        Component, Context, ElementRef, IntoNode, Node, Ref, State, Str, Style,
    };
    pub use crate::{
        AnyEvent, ClipboardEvent, CompositionEvent, DragEvent, FocusEvent, InputEvent, KeyboardEvent, MouseEvent,
        PointerEvent, TouchEvent, TransitionEvent, WheelEvent,
    };
    pub use crate::{Frame, Listen, Listener, ResizeWatch, Timer};
    pub use rx::{batch, untracked, Computed, Obs, ObsMap, ObsSet};
    pub use wasm_bindgen::{JsCast, JsValue};
    pub use web_sys::HtmlElement;
}
