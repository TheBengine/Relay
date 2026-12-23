// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/IMECompositionUtils.ts

use view::web::KeyboardEvent;

/// The key belongs to the writing of a character that takes several; it is nobody else's.
pub fn is_ime_composing(event: &KeyboardEvent) -> bool {
    event.is_composing() || event.key_code() == 229
}
