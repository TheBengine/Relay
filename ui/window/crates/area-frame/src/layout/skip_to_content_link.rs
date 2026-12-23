// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/app/SkipToContentLink.tsx

use crate::hooks::use_tab_key_focus_guard::use_tab_key_focus_guard;
use base::tr;
use css::App as styles;
use ui_base::accessibility::{focus_jump_section, JumpSection};
use view::prelude::*;

fn focus_main_content() {
    let main = dom::document().get_element_by_id("main-content");
    if let Some(main) = main.and_then(|main| main.dyn_into::<HtmlElement>().ok()) {
        let _ = main.focus();
    }
}
fn focus_section_or_main_content(section: JumpSection) {
    if !focus_jump_section(section) {
        focus_main_content();
    }
}

#[component]
pub fn SkipToContentLink() -> Node {
    let handle_skip_link_focus = use_tab_key_focus_guard();
    jsx! {
        <button type="button" className={styles::skipLink} onFocus={handle_skip_link_focus} onClick={focus_main_content}
            data-flx="app.app.app-wrapper.skip-link">
            {tr!("Skip to content")}
        </button>
    }
}

#[component]
pub fn AppSkipLinks() -> Node {
    let handle_skip_link_focus = use_tab_key_focus_guard();
    jsx! {
        <>
            <button type="button" className={styles::skipLink} onFocus={handle_skip_link_focus.clone()}
                onClick={|| focus_section_or_main_content(JumpSection::Messages)} data-flx="app.app.app-wrapper.skip-to-messages">
                {tr!("Skip to messages")}
            </button>
            <button type="button" className={styles::skipLink} onFocus={handle_skip_link_focus}
                onClick={|| focus_section_or_main_content(JumpSection::Composer)} data-flx="app.app.app-wrapper.skip-to-message-composer">
                {tr!("Skip to message composer")}
            </button>
        </>
    }
}
