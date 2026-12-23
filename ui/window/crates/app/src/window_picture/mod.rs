// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/{BootStateWriter,BootRevealSignal,BootStateBridge}.ts(x)

//! Keeps a picture of the window for the next start, and takes the one that shows away when the window is drawn.

use base::Str;
use host::session::session;
use host::timers::{now, Timer};
use rx::store;
use state::{initialization, messaging_messages, navigation, selected_channel, streamer_mode};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui_base::state::{layer_manager, LayerType};
use ui_base::theme::{theme, theme_profile, ThemeType};
use view::prelude::*;
use wasm_bindgen::prelude::*;

const FIRST_WRITE_DELAY_MS: f64 = 5_000.0;
const UNRESTORED_FIRST_WRITE_DELAY_MS: f64 = 1_000.0;
const DIRTY_DEBOUNCE_MS: f64 = 20_000.0;
const DIRTY_MAX_WAIT_MS: f64 = 120_000.0;
const SCREEN_CHANGE_DEBOUNCE_MS: f64 = 2_000.0;

mod js {
    use super::*;
    #[wasm_bindgen(module = "/src/window_picture/picture.js")]
    extern "C" {
        #[wasm_bindgen(catch)]
        pub async fn keep(account: &str, system_dark: Option<bool>, still_wanted: &Closure<dyn Fn() -> bool>) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn forget(account: &str) -> Result<JsValue, JsValue>;
        pub fn kept_accounts() -> Vec<String>;
        pub fn was_shown() -> bool;
        pub fn screen() -> String;
        pub fn is_shown() -> bool;
        pub fn drop();
        pub async fn reveal();
    }
}

#[derive(Default)]
struct Keeper {
    account: RefCell<Option<Str>>,
    /// Another account, or the same one signed in anew: what was begun for the last one is not written.
    generation: Cell<u32>,
    first_write_pending: Cell<bool>,
    dirty_since: Cell<Option<f64>>,
    changes: Cell<u32>,
    kept_screen: RefCell<Option<String>>,
    timer: RefCell<Option<Timer>>,
    is_writing: Cell<bool>,
}

store!(fn keeper() -> Keeper = Keeper::default(););

/// With a dialog or a menu open, or no channel, the last picture stays.
fn can_keep() -> bool {
    let layers = layer_manager();
    !streamer_mode().enabled()
        && selected_channel().current_channel_id().is_some()
        && ![LayerType::Modal, LayerType::Popout, LayerType::ContextMenu].into_iter().any(|kind| layers.has_type(kind))
}

fn system_dark() -> Option<bool> {
    (theme_profile().theme_preference() == ThemeType::System)
        .then(|| dom::window().match_media("(prefers-color-scheme: dark)").ok().flatten().map(|query| query.matches()))
        .flatten()
}

impl Keeper {
    fn arm(&'static self, account: Option<Str>) {
        self.generation.set(self.generation.get() + 1);
        self.timer.take();
        self.kept_screen.take();
        self.first_write_pending.set(account.is_some());
        self.dirty_since.set(account.as_ref().map(|_| now()));
        let is_some = account.is_some();
        self.account.replace(account);
        if is_some {
            self.schedule(if js::was_shown() { FIRST_WRITE_DELAY_MS } else { UNRESTORED_FIRST_WRITE_DELAY_MS });
        }
    }

    fn schedule(&'static self, ms: f64) {
        self.timer.replace(Some(Timer::after(ms.max(0.0), move || view::spawn(self.write()))));
    }

    fn mark_dirty(&'static self) {
        if self.account.borrow().is_none() {
            return;
        }
        self.changes.set(self.changes.get() + 1);
        let since = self.dirty_since.get().unwrap_or_else(now);
        self.dirty_since.set(Some(since));
        if self.first_write_pending.get() {
            self.schedule(since + FIRST_WRITE_DELAY_MS - now());
        } else {
            self.schedule_dirty(since);
        }
    }

    fn schedule_dirty(&'static self, since: f64) {
        if dom::document().visibility_state() != web_sys::VisibilityState::Visible {
            return;
        }
        let delay = DIRTY_DEBOUNCE_MS.min(since + DIRTY_MAX_WAIT_MS - now());
        let is_same_screen = self.kept_screen.borrow().as_ref() == Some(&js::screen());
        self.schedule(if is_same_screen { delay } else { delay.min(SCREEN_CHANGE_DEBOUNCE_MS) });
    }

    async fn write(&'static self) {
        let Some(account) = self.account.borrow().clone() else { return };
        if self.is_writing.get() || !rx::untracked(can_keep) {
            return;
        }
        self.is_writing.set(true);
        self.timer.take();
        let (generation, changes, screen) = (self.generation.get(), self.changes.get(), js::screen());
        let still_wanted = Closure::new(move || self.generation.get() == generation && rx::untracked(|| !streamer_mode().enabled()));
        let kept = js::keep(&account, rx::untracked(system_dark), &still_wanted).await;
        self.is_writing.set(false);
        if generation != self.generation.get() {
            return;
        }
        if let Err(error) = kept {
            LOG.warn(format!("the picture for the next start was not kept: {error:?}"));
        }
        self.first_write_pending.set(false);
        self.kept_screen.replace(Some(screen));
        self.dirty_since.set(None);
        if changes != self.changes.get() {
            self.mark_dirty();
        }
    }
}

static LOG: host::log::Logger = host::log::Logger::new("WindowPicture");

/// The account whose window shows, once it does.
fn shown_account() -> Option<Str> {
    if !initialization().is_ready() || streamer_mode().enabled() {
        return None;
    }
    session().current_account().filter(|account| account.is_valid).map(|account| account.key)
}

/// Who signed out, and everybody while Streamer Mode is on, leaves no picture behind.
fn forget_others() {
    let session = session();
    if !session.is_initialized() {
        return;
    }
    let hidden = streamer_mode().enabled().then(|| session.account_key()).flatten();
    let accounts = session.accounts();
    for kept in js::kept_accounts() {
        let is_signed_in = accounts.iter().any(|account| account.is_valid && *account.key == *kept);
        if !is_signed_in || hidden.as_deref() == Some(kept.as_str()) {
            view::spawn(async move {
                if let Err(error) = js::forget(&kept).await {
                    LOG.warn(format!("a picture was not removed: {error:?}"));
                }
            });
        }
    }
}

/// What makes the window differ from the picture.
fn changes() -> impl PartialEq + Clone {
    let layers = layer_manager();
    let open = [LayerType::Modal, LayerType::Popout, LayerType::ContextMenu].map(|kind| layers.has_type(kind));
    (messaging_messages().version(), open, theme().effective_theme(), navigation().pathname(), state::member_list().is_members_open())
}

/// The channel's messages are there, or there is no channel to wait for.
fn is_drawn() -> bool {
    let _ = messaging_messages().version();
    initialization().is_ready()
        && selected_channel()
            .current_channel_id()
            .is_none_or(|channel| messaging_messages().get_cached_messages(channel).is_some_and(|it| it.ready || it.error))
}

fn start_revealing() {
    if !js::is_shown() {
        return;
    }
    let address = || dom::window().location().pathname().unwrap_or_default();
    let page = address();
    let is_other_page = move || {
        (session().is_initialized() && !session().is_authenticated())
            || initialization().has_error()
            || streamer_mode().enabled()
            || {
                let _ = navigation().pathname();
                address() != page
            }
    };
    let decided = Rc::new(Cell::new(false));
    let first = decided.clone();
    rx::when(is_other_page, move || {
        if !first.replace(true) {
            js::drop();
        }
    })
    .forever();
    rx::when(is_drawn, move || {
        if !decided.replace(true) {
            view::spawn(js::reveal());
        }
    })
    .forever();
}

pub fn start() {
    start_revealing();
    let keeper = keeper();
    rx::autorun(forget_others).forever();
    rx::reaction(shown_account, |account, _| self::keeper().arm(account)).forever();
    rx::reaction(changes, |_, _| self::keeper().mark_dirty()).forever();
    let document = dom::document();
    let keep_listening = [
        Listener::new(&document, "visibilitychange", move |_: web::Event| {
            let Some(since) = keeper.dirty_since.get() else { return };
            if dom::document().visibility_state() == web_sys::VisibilityState::Hidden {
                view::spawn(keeper.write());
            } else {
                keeper.schedule_dirty(since);
            }
        }),
        Listener::new(&dom::window(), "resize", move |_: web::Event| keeper.mark_dirty()),
        Listener::with(&document, "scrollend", Listen::CAPTURE, move |_: web::Event| keeper.mark_dirty()),
        Listener::with(&document, "load", Listen::CAPTURE, move |event: web::Event| {
            if event.target().is_some_and(|it| it.has_type::<web_sys::HtmlImageElement>()) {
                keeper.mark_dirty();
            }
        }),
    ];
    std::mem::forget(keep_listening);
}
