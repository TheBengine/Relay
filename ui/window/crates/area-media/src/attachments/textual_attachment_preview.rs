// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/TextualAttachmentPreview.tsx

use base::wire::Attachment;
use view::prelude::*;

#[component]
pub fn TextualAttachmentPreview(attachment: Attachment, spoiler_hidden: bool) -> Node {
    let _ = (attachment, spoiler_hidden);
    Node::default()
}
