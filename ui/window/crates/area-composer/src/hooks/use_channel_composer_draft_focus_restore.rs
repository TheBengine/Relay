// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/useChannelComposerDraftFocusRestore.ts

use editor::composer::composer_handle::ComposerHandle;
use ui_base::utils::input_focus::can_focus_textarea;
use view::prelude::*;

/// A channel with a draft that is opened begins in its text field.
pub fn use_channel_composer_draft_focus_restore(
    handle: Ref<Option<ComposerHandle>>,
    editable: Ref<Option<HtmlElement>>,
    has_initial_draft: bool,
    may_take_focus: bool,
) {
    use_effect((), move || {
        if has_initial_draft && may_take_focus && can_focus_textarea(editable.get().as_ref()) {
            if let Some(handle) = handle.get() {
                handle.focus();
            }
        }
    });
}
