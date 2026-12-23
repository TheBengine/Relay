// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/nagbars/InstanceNoticeState.ts

use super::instance_notice_schedule::{is_instance_notice_live, next_instance_notice_change_at};
use crate::awaiting::user_area::{instance_notice, revalidate_discovery, InstanceNotice};
use base::time::now;
use std::cell::Cell;
use view::prelude::*;

const DISMISS_KEY_PREFIX: &str = "fluxer_instance_notice_dismissed:";
const LONGEST_TIMER_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;
const NOTICE_REFRESH_INTERVAL_MS: i32 = 5 * 60 * 1000;

thread_local! { static LAST_NOTICE_REFRESH_AT: Cell<f64> = Cell::new(now()); }

fn refresh_instance_notice_if_stale() {
    let now = now();
    if now - LAST_NOTICE_REFRESH_AT.get() < f64::from(NOTICE_REFRESH_INTERVAL_MS)
        || dom::document().visibility_state() != web::VisibilityState::Visible
    {
        return;
    }
    LAST_NOTICE_REFRESH_AT.set(now);
    revalidate_discovery();
}

pub fn use_instance_notice_refresh() {
    use_effect((), || {
        let refresh = |_: web::Event| refresh_instance_notice_if_stale();
        (
            Listener::new(&dom::document(), "visibilitychange", refresh),
            Listener::new(&dom::window(), "focus", refresh),
            Timer::every(NOTICE_REFRESH_INTERVAL_MS, refresh_instance_notice_if_stale),
        )
    });
}

rx::store! {
    pub fn instance_notice_dismissals() -> InstanceNoticeDismissals = InstanceNoticeDismissals { version: Obs::new(0) };
}
pub struct InstanceNoticeDismissals {
    version: Obs<u32>,
}
impl InstanceNoticeDismissals {
    pub fn is_dismissed(&self, id: &str) -> bool {
        self.version.get();
        host::storage::app().get(&format!("{DISMISS_KEY_PREFIX}{id}")).as_deref() == Some("1")
    }
    pub fn dismiss(&self, id: &str) {
        host::storage::app().set(&format!("{DISMISS_KEY_PREFIX}{id}"), "1");
        self.version.update(|version| *version += 1);
    }
}

pub fn use_visible_instance_notice() -> Option<InstanceNotice> {
    let notice = instance_notice();
    let tick = use_state(|| 0u32);
    use_effect((notice.clone(), tick.get()), with!((notice) move || {
        let next_change_at = next_instance_notice_change_at(&notice?, now())?;
        let wait = (next_change_at - now()).clamp(0.0, LONGEST_TIMER_MS);
        Some(Timer::after(wait as i32, move || tick.update(|tick| *tick += 1)))
    }));
    notice.filter(|notice| is_instance_notice_live(notice, now()) && !instance_notice_dismissals().is_dismissed(&notice.id))
}
