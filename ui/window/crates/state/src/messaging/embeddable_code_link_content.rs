// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/EmbeddableCodeLinkContent.ts, invite/utils/InviteUtils.ts and theme/utils/ThemeUtils.ts

use base::Str;
use std::rc::Rc;

#[derive(Default)]
pub struct CodeLinks {
    pub invites: Rc<[Str]>,
    pub themes: Rc<[Str]>,
}

/// The codes of the invites and themes that a message links to.
pub fn find_code_links(_content: &str) -> CodeLinks {
    CodeLinks::default()
}
