// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/StatusPage.ts

//! Trouble and planned work at the server, asked of its status page while there is one of the kind "Instatus".

mod summary;

use crate::app::instance_snapshot_store::fetch_text;
use crate::runtime_config;
use base::Str;
use host::log::Logger;
use rx::Obs;
use std::cell::{Cell, RefCell};
pub use summary::{IncidentImpact, IncidentStatus, MaintenanceStatus, StatusPageIncident, StatusPageMaintenance};
use summary::{compute_poll_delay, compute_retry_delay, select_active_status_page_maintenance};
use view::{Listener, Timer};

const LOGGER: Logger = Logger::new("StatusPage");
const POLL_RESUME_STALE_MS: f64 = 30.0 * 1000.0;
const STATUS_PAGE_FETCH_TIMEOUT_MS: u32 = 10 * 1000;

#[derive(Default)]
pub struct StatusPageStore {
    incident: Obs<Option<StatusPageIncident>>,
    scheduled_maintenance: Obs<Option<StatusPageMaintenance>>,
    poll_timer: RefCell<Option<Timer>>,
    check_in_flight_url: RefCell<Option<Str>>,
    last_checked_at: Cell<f64>,
    polling_requested: Cell<bool>,
    polling_started: Cell<bool>,
    unsupported_status_page_url: RefCell<Option<Str>>,
    consecutive_failures: Cell<usize>,
    resume_listeners: RefCell<Vec<Listener>>,
}

fn get_incident_status_page_url() -> Str {
    let config = runtime_config();
    if config.status_page_instatus() {
        config.status_page_url()
    } else {
        Str::EMPTY
    }
}

fn status_page_url_now() -> Str {
    rx::untracked(get_incident_status_page_url)
}

fn is_visible() -> bool {
    view::dom::document().visibility_state() == web_sys::VisibilityState::Visible
}

impl StatusPageStore {
    pub fn incident(&self) -> Option<StatusPageIncident> {
        self.incident.get()
    }
    pub fn scheduled_maintenance(&self) -> Option<StatusPageMaintenance> {
        self.scheduled_maintenance.get()
    }

    fn handle_status_page_url_change(&'static self) {
        rx::batch(|| {
            self.incident.set(None);
            self.scheduled_maintenance.set(None);
        });
        self.check_in_flight_url.take();
        self.last_checked_at.set(0.0);
        self.unsupported_status_page_url.take();
        self.consecutive_failures.set(0);
        self.stop_active_polling();
        self.reconcile_polling();
    }

    pub fn start_polling(&'static self) {
        self.polling_requested.set(true);
        self.reconcile_polling();
    }

    pub fn stop_polling(&self) {
        self.polling_requested.set(false);
        self.stop_active_polling();
    }

    fn can_be_asked(&self, url: &Str) -> bool {
        !url.is_empty() && self.unsupported_status_page_url.borrow().as_ref() != Some(url)
    }

    fn reconcile_polling(&'static self) {
        if !self.polling_requested.get() || !self.can_be_asked(&status_page_url_now()) {
            self.stop_active_polling();
            return;
        }
        if self.polling_started.replace(true) {
            return;
        }
        let resume = move |_: web_sys::Event| self.refresh_if_stale();
        *self.resume_listeners.borrow_mut() = vec![
            Listener::new(&view::dom::document(), "visibilitychange", resume),
            Listener::new(&view::dom::window(), "focus", resume),
            Listener::new(&view::dom::window(), "online", resume),
        ];
        view::spawn(self.check_incidents());
        self.schedule_poll();
    }

    fn stop_active_polling(&self) {
        if self.polling_started.replace(false) {
            self.resume_listeners.take();
            self.poll_timer.take();
        }
    }

    fn schedule_poll(&'static self) {
        if !self.polling_started.get() {
            return;
        }
        let timer = Timer::after(self.compute_next_delay() as i32, move || {
            if is_visible() {
                view::spawn(self.refresh_and_reschedule());
            } else {
                self.schedule_poll();
            }
        });
        // The old one may be the one that runs now; it is dropped once it is done.
        let old = self.poll_timer.replace(Some(timer));
        view::spawn(async move { drop(old) });
    }

    fn compute_next_delay(&self) -> f64 {
        match self.consecutive_failures.get() {
            0 => compute_poll_delay(self.scheduled_maintenance.get_untracked().as_ref(), base::time::now(), js_sys::Math::random()),
            failures => compute_retry_delay(failures),
        }
    }

    /// Asks once at a time; a second call for the same page does not wait for the first.
    pub async fn check_incidents(&'static self) {
        let url = status_page_url_now();
        if !self.can_be_asked(&url) || self.check_in_flight_url.borrow().as_ref() == Some(&url) {
            return;
        }
        *self.check_in_flight_url.borrow_mut() = Some(url.clone());
        self.fetch_incidents(&url).await;
        let mine = self.check_in_flight_url.borrow().as_ref() == Some(&url);
        if mine {
            self.last_checked_at.set(base::time::now());
            self.check_in_flight_url.take();
        }
    }

    async fn fetch_incidents(&'static self, url: &Str) {
        let Ok(answer) = fetch_text(&format!("{url}/summary.json"), &[], STATUS_PAGE_FETCH_TIMEOUT_MS).await else {
            return self.record_failure(url);
        };
        if !(200..300).contains(&answer.status) {
            if matches!(answer.status, 400..=499) && !matches!(answer.status, 408 | 429) {
                self.mark_status_page_unsupported(url);
            } else {
                self.record_failure(url);
            }
            return;
        }
        let Some(summary) = summary::read_summary(&answer.text) else { return self.mark_status_page_unsupported(url) };
        let mut maintenance = select_active_status_page_maintenance(&summary.active_maintenances);
        if maintenance.is_none() && summary.is_under_maintenance {
            maintenance = select_active_status_page_maintenance(&self.fetch_component_maintenances(url).await);
        }
        if *url != status_page_url_now() {
            return;
        }
        self.consecutive_failures.set(0);
        rx::batch(|| {
            self.incident.set(summary::incident_of(summary.active_incident, maintenance.as_ref()));
            self.scheduled_maintenance.set(maintenance);
        });
    }

    fn record_failure(&self, url: &Str) {
        if *url == status_page_url_now() {
            self.consecutive_failures.set(self.consecutive_failures.get() + 1);
            LOGGER.warn("Failed to fetch status page");
        }
    }

    fn mark_status_page_unsupported(&self, url: &Str) {
        if *url != status_page_url_now() {
            return;
        }
        LOGGER.warn("Stopped polling the status page because it is not an Instatus page");
        *self.unsupported_status_page_url.borrow_mut() = Some(url.clone());
        rx::batch(|| {
            self.incident.set(None);
            self.scheduled_maintenance.set(None);
        });
        self.stop_active_polling();
    }

    async fn fetch_component_maintenances(&self, url: &Str) -> Vec<summary::InstatusMaintenance> {
        match fetch_text(&format!("{url}/components.json"), &[], STATUS_PAGE_FETCH_TIMEOUT_MS).await {
            Ok(answer) if (200..300).contains(&answer.status) => summary::read_component_maintenances(&answer.text),
            Ok(_) => Vec::new(),
            Err(_) => {
                LOGGER.warn("Failed to fetch status page components");
                Vec::new()
            }
        }
    }

    pub fn refresh_for_connection_issue(&'static self) {
        self.refresh_if_stale();
    }

    async fn refresh_and_reschedule(&'static self) {
        self.check_incidents().await;
        self.schedule_poll();
    }

    fn refresh_if_stale(&'static self) {
        if !is_visible() {
            return;
        }
        let stale_after = match self.consecutive_failures.get() {
            0 => POLL_RESUME_STALE_MS,
            failures => compute_retry_delay(failures),
        };
        if base::time::now() - self.last_checked_at.get() < stale_after {
            return;
        }
        self.poll_timer.take();
        view::spawn(self.refresh_and_reschedule());
    }
}

rx::store!(pub fn status_page() -> StatusPageStore = StatusPageStore::default(););

pub fn start() {
    rx::reaction(get_incident_status_page_url, |_, _| status_page().handle_status_page_url_change()).forever();
}
