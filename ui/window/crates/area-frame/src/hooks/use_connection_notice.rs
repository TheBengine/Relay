// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useConnectionNotice.ts

// Relay names no status page and switches accounts itself: a notice is its sentence, never an address or "Switch account".

use crate::awaiting::user_area::{client_booting, client_reconnecting, start_failed};
use base::tr;
use view::prelude::*;

const BOOT_NOTICE_DELAY_MS: i32 = 3_000;

#[derive(Clone, PartialEq, Debug)]
pub struct ConnectionNotice {
    pub message: Str,
    pub show_retry: bool,
}

fn connection_notice(booting: bool, boot_stalled: bool, reconnecting: bool, failed: bool) -> Option<ConnectionNotice> {
    let connection_unavailable = failed || if booting { boot_stalled } else { reconnecting };
    connection_unavailable.then(|| {
        if reconnecting {
            ConnectionNotice { message: tr!("Connection lost. Reconnecting…"), show_retry: false }
        } else {
            ConnectionNotice { message: tr!("Connection issues?"), show_retry: failed }
        }
    })
}

pub fn use_connection_notice() -> Option<ConnectionNotice> {
    let booting = client_booting();
    let boot_stalled = use_state(|| false);
    use_effect(booting, move || {
        if !booting {
            boot_stalled.set(false);
            return None;
        }
        Some(Timer::after(BOOT_NOTICE_DELAY_MS, move || boot_stalled.set(true)))
    });
    connection_notice(booting, boot_stalled.get(), client_reconnecting(), start_failed())
}

#[cfg(test)]
mod tests {
    use super::connection_notice;

    #[test]
    fn notices() {
        let says = |booting, stalled, reconnecting, failed| {
            connection_notice(booting, stalled, reconnecting, failed).map(|notice| (notice.message.to_string(), notice.show_retry))
        };
        assert_eq!(says(false, false, false, false), None);
        assert_eq!(says(true, false, false, false), None);
        assert_eq!(says(true, true, false, false), Some(("Connection issues?".into(), false)));
        assert_eq!(says(true, false, false, true), Some(("Connection issues?".into(), true)));
        assert_eq!(says(false, false, true, false), Some(("Connection lost. Reconnecting…".into(), false)));
    }
}
