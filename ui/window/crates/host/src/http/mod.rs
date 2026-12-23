// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/transport/RestTransport.ts

//! Requests to the server.
//!
//! ```ignore
//! let sent: Message = http::post(format!("/channels/{channel}/messages")).json(&message).send().await?;
//! http::delete(path).reason(reason).done().await?;
//! ```

mod error;
mod pacing;
mod request;
mod sudo;
mod transport;

pub use crate::abort::Abort;
pub use error::{with_relay_reason, Error, Kind, Refusal};
pub use request::{delete, get, patch, post, put, Method, Request};
pub(crate) use sudo::sudo;
pub use sudo::{forget_sudo, install_captcha, install_sudo, Later, Sudo};
pub(crate) use transport::{configure, Routing};
pub use transport::{answer_with, on_blocked, Blocked, Body, Outgoing, Reply};


/// Another account may ask at once.
pub(crate) fn forget_pacing() {
    pacing::clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::turns::spawn;
    use serde_json::{json, Value};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn asks_and_understands_answers() {
        crate::session::session().pretend(base::Id(1), "secret");
        let asked = Rc::new(RefCell::new(Vec::new()));
        let note = asked.clone();
        answer_with(move |out| {
            note.borrow_mut().push(format!("{:?} {}", out.method, out.url));
            match out.url.contains("missing") {
                true => Reply::of(404, json!({"code": "UNKNOWN_CHANNEL", "message": "Unknown Channel"})),
                false => Reply::of(200, json!({"id": "5"})),
            }
        });
        let done = Rc::new(RefCell::new(0));
        let count = done.clone();
        spawn(async move {
            let answer: Value = get("/channels/5").query("limit", 50).query("q", "a b").send().await.unwrap();
            assert_eq!(answer["id"], "5");
            let error = delete("/missing").done().await.unwrap_err();
            assert_eq!((error.status, error.has_code("UNKNOWN_CHANNEL")), (404, true));
            *count.borrow_mut() += 1;
        });
        assert_eq!(*done.borrow(), 1);
        assert_eq!(asked.borrow().len(), 2);
        assert!(asked.borrow()[0].contains("/channels/5?limit=50&q=a"), "{asked:?}");
    }
}
