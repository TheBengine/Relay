// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/gateway/transport/GatewayWireTransport.ts

//! The WebSocket itself. Tests without a browser get one end of a line that they hold themselves.

use std::rc::Rc;

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(super) enum Heard {
    Open,
    Text(String),
    /// Not text, which nothing here can read.
    Binary,
    Close { code: u16, reason: String },
    Error,
}

pub(super) trait Transport {
    fn is_open(&self) -> bool;
    fn send(&self, text: &str) -> bool;
    fn close(&self, code: u16, reason: &str);
}

/// Dropping the answer ends the connection, and nothing more is heard.
#[cfg(target_arch = "wasm32")]
pub(super) fn open(url: &str, hear: Rc<dyn Fn(Heard)>) -> Result<Rc<dyn Transport>, String> {
    Ok(Rc::new(browser::Socket::open(url, hear)?))
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use super::{Heard, Rc, Transport};
    use view::Listener;
    use wasm_bindgen::JsCast;
    use web_sys::{CloseEvent, Event, MessageEvent, WebSocket};

    pub struct Socket {
        socket: WebSocket,
        _listeners: [Listener; 4],
    }

    impl Socket {
        pub fn open(url: &str, hear: Rc<dyn Fn(Heard)>) -> Result<Self, String> {
            let socket = WebSocket::new(url).map_err(|error| format!("{error:?}"))?;
            let kept = kept_sockets();
            kept.iter().for_each(|kept| drop(kept.add(&socket)));
            let hears = || hear.clone();
            let (open, text, close, error) = (hears(), hears(), hears(), hears());
            let listeners = [
                Listener::new(&socket, "open", move |_: Event| open(Heard::Open)),
                Listener::new(&socket, "message", move |event: MessageEvent| {
                    text(event.data().as_string().map_or(Heard::Binary, Heard::Text));
                }),
                Listener::new(&socket, "close", move |event: CloseEvent| {
                    close(Heard::Close { code: event.code(), reason: event.reason() });
                }),
                Listener::new(&socket, "error", move |_: Event| error(Heard::Error)),
            ];
            Ok(Self { socket, _listeners: listeners })
        }
    }

    impl Transport for Socket {
        fn is_open(&self) -> bool {
            self.socket.ready_state() == WebSocket::OPEN
        }
        fn send(&self, text: &str) -> bool {
            self.socket.send_with_str(text).is_ok()
        }
        fn close(&self, code: u16, reason: &str) {
            // A page may only use 1000 and 3000 to 4999, and reasons up to 123 bytes.
            let _ = self.socket.close_with_code_and_reason(code, reason);
        }
    }

    /// Where crash.js finds what it must close after a panic.
    fn kept_sockets() -> Option<js_sys::Set> {
        js_sys::Reflect::get(&view::dom::window(), &"__relaySockets".into()).ok()?.dyn_into().ok()
    }

    impl Drop for Socket {
        fn drop(&mut self) {
            kept_sockets().iter().for_each(|kept| {
                kept.delete(&self.socket);
            });
            if self.socket.ready_state() <= WebSocket::OPEN {
                let _ = self.socket.close();
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) use still::open;

#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) mod still {
    use super::{Heard, Rc, Transport};
    use std::cell::{Cell, RefCell};

    /// The server's end.
    pub struct Line {
        pub url: String,
        pub sent: RefCell<Vec<serde_json::Value>>,
        pub closed: Cell<Option<u16>>,
        pub hear: Rc<dyn Fn(Heard)>,
    }

    thread_local!(static LINES: RefCell<Vec<Rc<Line>>> = const { RefCell::new(Vec::new()) });

    pub fn open(url: &str, hear: Rc<dyn Fn(Heard)>) -> Result<Rc<dyn Transport>, String> {
        let line = Line { url: url.into(), sent: RefCell::new(Vec::new()), closed: Cell::new(None), hear };
        let line = Rc::new(line);
        LINES.with_borrow_mut(|lines| lines.push(line.clone()));
        Ok(line)
    }

    /// The connections made since the last call.
    #[cfg(test)]
    pub fn opened() -> Vec<Rc<Line>> {
        LINES.take()
    }

    impl Transport for Line {
        fn is_open(&self) -> bool {
            self.closed.get().is_none()
        }
        fn send(&self, text: &str) -> bool {
            self.sent.borrow_mut().extend(serde_json::from_str::<serde_json::Value>(text));
            true
        }
        fn close(&self, code: u16, _reason: &str) {
            self.closed.set(Some(code));
        }
    }
}
