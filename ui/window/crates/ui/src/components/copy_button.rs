// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/CopyButton.tsx

use crate::commands::text_copy_commands;
use crate::FocusRing;
use base::texts;
use icons::{CheckCircleIcon, ClipboardIcon};
use view::prelude::*;

const COPIED_FEEDBACK_DURATION_MS: i32 = 2000;

pub(crate) fn stop_propagation_on_enter_space(e: KeyboardEvent) {
    if ui_base::utils::keyboard_utils::is_keyboard_activation_key(&e.key()) {
        e.stop_propagation();
    }
}

#[component]
pub fn CopyButton(
    value: Str,
    label: Str,
    class_name: Option<Str>,
    visible_class_name: Option<Str>,
    button_class_name: Option<Str>,
    icon_class_name: Option<Str>,
    disabled: bool,
) -> Node {
    let is_copied = use_state(|| false);
    let reset = use_ref(|| None::<Timer>);
    let handle_copy = move || {
        let value = value.clone();
        view::spawn(async move {
            text_copy_commands::copy(&value, false).await;
        });
        is_copied.set(true);
        reset.set(Some(Timer::after(COPIED_FEEDBACK_DURATION_MS, move || is_copied.set(false))));
    };
    let copied = is_copied.get();
    jsx! {
        <div className={cx![class_name, copied.then_some(visible_class_name)]} data-flx="ui.copy-button.div">
            <FocusRing offset={-2.0} data-flx="ui.copy-button.focus-ring">
                <button
                    type="button"
                    onClick={handle_copy}
                    onKeyDown={stop_propagation_on_enter_space}
                    aria-label={if copied { texts::COPIED.into() } else { label }}
                    className={button_class_name}
                    disabled={disabled}
                    data-flx="ui.copy-button.button.copy"
                >
                    {if copied {
                        jsx! { <CheckCircleIcon className={icon_class_name} data-flx="ui.copy-button.check-circle-icon" /> }
                    } else {
                        jsx! { <ClipboardIcon className={icon_class_name} data-flx="ui.copy-button.clipboard-icon" /> }
                    }}
                </button>
            </FocusRing>
        </div>
    }
}
