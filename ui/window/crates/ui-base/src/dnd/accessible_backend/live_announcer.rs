// SPDX-License-Identifier: AGPL-3.0-or-later
// From @react-aria/live-announcer 3 (react-aria 3.54: live-announcer/LiveAnnouncer)

//! A place on the page that a screen reader reads out when text is put into it.

use std::cell::RefCell;
use view::prelude::*;
use view::web::Element;

const LIVEREGION_TIMEOUT_DELAY: i32 = 7000;

struct LiveAnnouncer {
    node: Element,
    assertive: Element,
}

thread_local! {
    static ANNOUNCER: RefCell<Option<LiveAnnouncer>> = const { RefCell::new(None) };
}

impl LiveAnnouncer {
    fn new() -> Option<Self> {
        let node = dom::document().create_element("div").ok()?;
        let _ = node.set_attribute("data-live-announcer", "true");
        let style = node.dyn_ref::<HtmlElement>()?.style();
        for (name, value) in [
            ("border", "0"),
            ("clip", "rect(0 0 0 0)"),
            ("clip-path", "inset(50%)"),
            ("height", "1px"),
            ("margin", "-1px"),
            ("overflow", "hidden"),
            ("padding", "0"),
            ("position", "absolute"),
            ("width", "1px"),
            ("white-space", "nowrap"),
        ] {
            let _ = style.set_property(name, value);
        }
        let log = |live| {
            let log = dom::document().create_element("div").ok()?;
            for (name, value) in [("role", "log"), ("aria-live", live), ("aria-relevant", "additions")] {
                let _ = log.set_attribute(name, value);
            }
            node.append_child(&log).ok()?;
            Some(log)
        };
        let assertive = log("assertive")?;
        log("polite")?;
        dom::document().body()?.prepend_with_node_1(&node).ok()?;
        Some(Self { node, assertive })
    }

    fn announce(&self, message: &str) {
        let Ok(node) = dom::document().create_element("div") else { return };
        node.set_text_content(Some(message));
        let _ = self.assertive.append_child(&node);
        if !message.is_empty() {
            view::set_timeout(LIVEREGION_TIMEOUT_DELAY, move || node.remove());
        }
    }
}

/// Reads `message` out at once, whatever is being read.
pub fn announce(message: &str) {
    let known = ANNOUNCER.with_borrow(|announcer| {
        announcer.as_ref().map(|announcer| announcer.announce(message)).is_some()
    });
    if known {
        return;
    }
    ANNOUNCER.set(LiveAnnouncer::new());
    // A region is only read out when it stood there before its text.
    let message = message.to_owned();
    view::set_timeout(100, move || {
        ANNOUNCER.with_borrow(|announcer| {
            if let Some(announcer) = announcer.as_ref().filter(|announcer| announcer.node.is_connected()) {
                announcer.announce(&message);
            }
        });
    });
}

pub fn destroy_announcer() {
    if let Some(announcer) = ANNOUNCER.take() {
        announcer.node.remove();
    }
}
