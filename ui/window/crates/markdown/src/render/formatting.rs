// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/common/FormattingElements.tsx

use view::prelude::*;

pub(super) fn strong(children: Vec<Node>) -> Node {
    jsx! { <strong data-flx="messaging.markdown.renderers.common.formatting-elements.strong-renderer.strong">{children}</strong> }
}

pub(super) fn emphasis(children: Vec<Node>) -> Node {
    jsx! { <em data-flx="messaging.markdown.renderers.common.formatting-elements.emphasis-renderer.em">{children}</em> }
}

pub(super) fn underline(children: Vec<Node>) -> Node {
    jsx! { <u data-flx="messaging.markdown.renderers.common.formatting-elements.underline-renderer.u">{children}</u> }
}

pub(super) fn strikethrough(children: Vec<Node>) -> Node {
    jsx! { <s data-flx="messaging.markdown.renderers.common.formatting-elements.strikethrough-renderer.s">{children}</s> }
}
