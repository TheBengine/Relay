// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/PreloadableUserPopout.tsx

use state::slots::{self, AuthorPopout};
use view::prelude::*;

/// Who wrote it, on a click; the area for profiles draws it.
pub fn author_popout(popout: AuthorPopout) -> Node {
    if slots::AUTHOR_POPOUT.is_filled() {
        slots::AUTHOR_POPOUT.call(popout)
    } else {
        popout.child
    }
}
