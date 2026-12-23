// SPDX-License-Identifier: AGPL-3.0-or-later

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    crate::presence::presence::start();
}
