// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useInputFocusManagement.ts

use super::input_focus_manager::{can_focus_textarea, safe_focus};
use view::prelude::*;

#[derive(Clone, Copy)]
pub struct InputFocusManagement {
    textarea: Ref<Option<HtmlElement>>,
}
impl InputFocusManagement {
    pub fn safe_focus_textarea(self, force: bool) -> bool {
        self.textarea.get().is_some_and(|textarea| safe_focus(&textarea, force))
    }
    pub fn can_focus(self) -> bool {
        self.textarea.get().is_some_and(|textarea| can_focus_textarea(Some(&textarea)))
    }
}

pub fn use_input_focus_management(textarea: Ref<Option<HtmlElement>>) -> InputFocusManagement {
    InputFocusManagement { textarea }
}
