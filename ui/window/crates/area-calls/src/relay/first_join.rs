// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/voice/RelayFirstJoin.ts

use serde::Deserialize;
use ::state::slots::OPEN_RELAY_SOUND_SETUP;
use std::cell::RefCell;

#[derive(Deserialize)]
struct Setup {
    #[serde(default)]
    offered: Option<bool>,
}
type Then = Box<dyn FnOnce()>;

thread_local! { static WAITING: RefCell<Option<Vec<Then>>> = const { RefCell::new(None) }; }

/// "Set up your sound" is offered once, before the first call takes the devices. `then` runs when it is over,
/// at once if it was offered before, or if Relay cannot say.
pub fn relay_before_first_join(already_in_call: bool, then: impl FnOnce() + 'static) {
    if already_in_call || !host::relay::is_connected() {
        then();
        return;
    }
    let running = WAITING.with_borrow_mut(|waiting| {
        let running = waiting.is_some();
        waiting.get_or_insert_default().push(Box::new(then));
        running
    });
    if running {
        return;
    }
    view::spawn(async {
        let answer = host::relay::invoke::<Option<Setup>>("audio.setup.get", &()).await;
        let offered = answer.ok().flatten().and_then(|setup| setup.offered) != Some(false);
        if offered || !OPEN_RELAY_SOUND_SETUP.is_filled() {
            over();
        } else {
            OPEN_RELAY_SOUND_SETUP.call(view::Callback::new(|()| over()));
        }
    });
}

fn over() {
    let waiting = WAITING.take().unwrap_or_default();
    waiting.into_iter().for_each(|then| then());
}
