// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/BootStateWriter.ts

//! Keeps what the window shows, a moment after it changed and when it is hidden.

use super::{clear, js, LOG, PAIRED};
use base::time::now;
use host::session::session;
use serde_json::json;
use state::boot_state::{self, FrameRecord};
use state::{member_list, messaging_messages, navigation, selected_channel, streamer_mode};
use std::cell::{Cell, RefCell};
use ui::commands::modal_commands;
use ui::state::context_menu::context_menu;
use ui_base::state::dimension::dimension;
use ui_base::state::layer_manager::{layer_manager, LayerType};
use ui_base::theme::{theme, theme_profile, ThemeType};
use view::prelude::*;

const FIRST_WRITE_DELAY_MS: f64 = 5_000.0;
const UNRESTORED_FIRST_WRITE_DELAY_MS: f64 = 1_000.0;
const DIRTY_DEBOUNCE_MS: f64 = 20_000.0;
const DIRTY_MAX_WAIT_MS: f64 = 120_000.0;
const SCREEN_CHANGE_DEBOUNCE_MS: f64 = 2_000.0;

rx::store!(fn writer() -> Writer = Writer::default(););

#[derive(Default)]
struct Writer {
    armed: RefCell<Option<Str>>,
    /// Another account, or nobody: what is under way for the one before is not written.
    generation: Cell<u32>,
    first_write_pending: Cell<bool>,
    dirty_since: Cell<Option<f64>>,
    held_until: Cell<f64>,
    screen_version: Cell<u32>,
    timer: RefCell<Option<Timer>>,
    in_flight: Cell<bool>,
    rerun_requested: Cell<bool>,
}

enum Paired {
    With(Option<FrameRecord>),
    /// The one before is kept until a picture can be taken.
    Held,
}

/// What a picture shows; another one is taken when it changes.
fn screen_signature() -> String {
    let selected = selected_channel().current_channel_id();
    let at = selected.filter(|id| !dimension().channel_pinned_to_end(*id)).and_then(|id| dimension().channel(id));
    let page = dom::window();
    let size = |value: Result<JsValue, JsValue>| {
        let value = value.ok().and_then(|value| value.as_f64()).unwrap_or(0.0);
        (value * page.device_pixel_ratio()).round()
    };
    json!([
        &*navigation().pathname(),
        size(page.inner_width()),
        size(page.inner_height()),
        format!("{:?}", theme().effective_theme()),
        member_list().is_members_open(),
        streamer_mode().enabled(),
        at.map(|at| at.scroll_top.round()),
    ])
    .to_string()
}

fn picture_blocker() -> Option<&'static str> {
    let open = |kind| layer_manager().has_type(kind);
    match () {
        () if streamer_mode().enabled() => Some("streamer mode is on"),
        () if selected_channel().current_channel_id().is_none() => Some("no channel is open"),
        () if open(LayerType::Modal) || modal_commands::has_modal_open() => Some("a modal is open"),
        () if open(LayerType::Popout) => Some("a popout is open"),
        () if open(LayerType::ContextMenu) || context_menu().current().is_some() => Some("a context menu is open"),
        () => None,
    }
}

fn is_visible() -> bool {
    !dom::document().hidden()
}

impl Writer {
    fn arm(&'static self, account_key: Option<Str>) {
        if *self.armed.borrow() == account_key {
            return;
        }
        self.generation.set(self.generation.get() + 1);
        self.timer.take();
        self.first_write_pending.set(account_key.is_some());
        self.dirty_since.set(account_key.as_ref().map(|_| now()));
        let is_armed = account_key.is_some();
        self.armed.replace(account_key);
        if is_armed {
            self.schedule(if js::frame_was_shown() { FIRST_WRITE_DELAY_MS } else { UNRESTORED_FIRST_WRITE_DELAY_MS });
        }
    }

    fn mark_dirty(&'static self) {
        if self.armed.borrow().is_none() {
            return;
        }
        self.screen_version.set(self.screen_version.get().wrapping_add(1));
        let since = self.dirty_since.get().unwrap_or_else(now);
        self.dirty_since.set(Some(since));
        if self.first_write_pending.get() {
            self.schedule(since + FIRST_WRITE_DELAY_MS - now());
        } else {
            self.schedule_dirty();
        }
    }

    fn schedule_dirty(&'static self) {
        let Some(since) = self.dirty_since.get() else { return };
        if self.armed.borrow().is_none() || self.first_write_pending.get() || !is_visible() {
            return;
        }
        let now = now();
        let delay = DIRTY_DEBOUNCE_MS.min(since + DIRTY_MAX_WAIT_MS - now).max(self.held_until.get() - now);
        let signature = rx::untracked(screen_signature);
        let has_changed = PAIRED.with_borrow(|frame| frame.as_ref().is_none_or(|frame| frame.signature != signature));
        self.schedule(if has_changed { delay.min(SCREEN_CHANGE_DEBOUNCE_MS) } else { delay });
    }

    fn schedule(&'static self, delay: f64) {
        self.timer.replace(Some(Timer::after(delay.max(0.0) as i32, || self.write())));
    }

    fn write(&'static self) {
        self.timer.take();
        if self.in_flight.replace(true) {
            self.rerun_requested.set(true);
            return;
        }
        view::spawn(async {
            self.run_write().await;
            self.in_flight.set(false);
            if self.rerun_requested.replace(false) {
                self.schedule_dirty();
            }
        });
    }

    async fn pair_picture(&self) -> Paired {
        let signature = rx::untracked(screen_signature);
        let blocker = rx::untracked(picture_blocker);
        if blocker.is_none() {
            // Once more when the window changed meanwhile.
            for _ in 0..2 {
                let version = self.screen_version.get();
                let layout = js::measure_layout();
                let follows_system = theme_profile().theme_preference() == ThemeType::System;
                let system_dark = follows_system.then(|| rx::untracked(|| theme().system_prefers_dark()));
                let taken = js::capture(system_dark).await.ok().and_then(|text| text.as_string());
                if version == self.screen_version.get() {
                    let Some(id) = taken.and_then(|text| js::keep_picture(&text)) else { break };
                    let frame = FrameRecord { id, signature, layout: Some(layout) };
                    PAIRED.replace(Some(frame.clone()));
                    return Paired::With(Some(frame));
                }
            }
            return Paired::With(None);
        }
        let paired = PAIRED.with_borrow(Clone::clone);
        match paired {
            Some(_) => {
                LOG.debug(format!("Keeping the last visit until a picture can be taken: {}", blocker.unwrap_or_default()));
                Paired::Held
            }
            None => Paired::With(None),
        }
    }

    async fn run_write(&'static self) {
        let Some(account_key) = self.armed.borrow().clone() else { return };
        let generation = self.generation.get();
        let is_over = || generation != self.generation.get() || rx::untracked(|| streamer_mode().enabled());
        if is_over() {
            return;
        }
        if is_visible() {
            let _ = js::idle().await;
        }
        let frame = match self.pair_picture().await {
            Paired::With(frame) => frame,
            Paired::Held => return self.held_until.set(now() + DIRTY_MAX_WAIT_MS),
        };
        self.held_until.set(0.0);
        if is_over() {
            return;
        }
        let picture = frame.as_ref().map(|frame| frame.id.clone());
        let Some(kept) = boot_state::capture(&account_key, frame, js::visible_sources()) else { return };
        self.dirty_since.set(None);
        self.first_write_pending.set(false);
        let Ok(payload) = serde_json::to_vec(&kept) else { return };
        match js::write(&account_key, js_sys::Uint8Array::from(&payload[..]), picture).await {
            // Too large, or the account was signed out while it was written.
            Ok(written) if written.as_bool() != Some(true) || generation != self.generation.get() => clear(&account_key),
            Ok(_) => {}
            Err(error) => LOG.warn(format!("The last visit could not be kept: {error:?}")),
        }
    }
}

/// What was kept of accounts that are not signed in any more goes.
fn forget_signed_out() {
    for account_key in js::kept_accounts() {
        let is_signed_in = session().account(&account_key).is_some_and(|account| !account.token.is_empty());
        if !is_signed_in {
            clear(&account_key);
        }
    }
}

/// `installBootStateWriter`. Once, for as long as the page is open.
pub fn install() {
    if !js::is_usable() {
        return;
    }
    let armed = || {
        let is_live = state::initialization().is_ready() && !streamer_mode().enabled();
        let account_key = session().account_key().filter(|_| is_live)?;
        session().account(&account_key).filter(|account| !account.token.is_empty()).map(|_| account_key)
    };
    writer().arm(rx::untracked(armed));
    rx::reaction(armed, |account_key, _| writer().arm(account_key.clone())).forever();
    let shown = || {
        let selected = selected_channel().current_channel_id();
        let layers = (modal_commands::has_modal_open(), crate::awaiting::user_area::has_popouts_open(), context_menu().current().is_some());
        let scroll = selected.and_then(|id| dimension().channel(id)).map(|at| (at.scroll_top, at.scroll_height));
        (messaging_messages().version(), layers, screen_signature(), scroll.map(|(a, b)| (a as i64, b as i64)))
    };
    rx::reaction(shown, |_, _| writer().mark_dirty()).forever();
    host::gateway::on_event(|_| writer().mark_dirty()).forever();
    rx::reaction(
        || streamer_mode().enabled(),
        |enabled, _| {
            if let Some(account_key) = session().account_key().filter(|_| enabled) {
                clear(&account_key);
            }
        },
    )
    .forever();
    rx::reaction(|| (session().is_initialized(), session().accounts()), |_, _| forget_signed_out()).forever();
    forget_signed_out();
    let document = dom::document();
    Listener::new(&document, "visibilitychange", |_: web::Event| {
        if is_visible() {
            writer().schedule_dirty();
        } else if writer().dirty_since.get().is_some() {
            writer().write();
        }
    })
    .forever();
    for name in ["load", "error"] {
        let settled = |event: web::Event| {
            let image = event.target().and_then(|target| target.dyn_into::<web::HtmlImageElement>().ok());
            if image.is_some_and(|image| image.closest("#root").is_ok_and(|root| root.is_some())) {
                writer().mark_dirty();
            }
        };
        Listener::with(&document, name, Listen::CAPTURE, settled).forever();
    }
    Listener::new(&dom::window(), "resize", |_: web::Event| writer().mark_dirty()).forever();
}
