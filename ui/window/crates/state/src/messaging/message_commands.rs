// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/MessageCommands.tsx

//! Left out: editing on a phone, the developer's delays and forced failures, and the windows kept from the last
//! visit (`reconcileSeeded`, `deferCommit`, MessageAuthorPrefetch.ts), which `messaging_messages` does not have either.

mod changing;
mod dialogs;
mod fetching;
mod local;
mod sending;

#[cfg(test)]
mod tests;

pub use changing::*;
pub use dialogs::{can_report_message, confirm_published_message_edit, request_delete_message, show_delete_confirmation};
pub use fetching::*;
pub use local::*;
pub use sending::*;

use host::log::Logger;

const LOGGER: Logger = Logger::new("MessageCommands");
