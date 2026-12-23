// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/CopyLinkSection.tsx

use crate::components::form::Input;
use crate::Button;
use base::{texts, tr};
use css::CopyLinkSection as styles;
use std::future::Future;
use std::pin::Pin;
use view::prelude::*;

/// More for the input (`inputProps`, `placeholder`, `onInputClick`) goes in `{..rest}`.
#[component]
pub fn CopyLinkSection(
    label: Node,
    value: Str,
    /// Answers whether it was copied.
    on_copy: Option<Callback<(), Pin<Box<dyn Future<Output = bool>>>>>,
    copy_disabled: bool,
    /// In place of the button that copies.
    right_element: Node,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let copied = use_state(|| false);
    let timer = use_ref(|| None::<Timer>);
    let is_empty = value.is_empty();
    use_effect(value.clone(), move || {
        if is_empty {
            copied.set(false);
        }
    });
    use_effect((), move || move || timer.set(None));
    let copy = on_copy.map(|on_copy| {
        let handle_copy = move || {
            let work = on_copy.run();
            view::spawn(async move {
                if work.await {
                    copied.set(true);
                    timer.set(Some(Timer::after(3000, move || copied.set(false))));
                }
            });
        };
        jsx! {
            <Button compact fitContent onClick={handle_copy} disabled={is_empty || copy_disabled} data-flx="app.copy-link-section.button.copy">
                {if copied.get() { tr!(texts::COPIED) } else { tr!("Copy") }}
            </Button>
        }
    });
    let right_element = if right_element.is_empty() { copy.unwrap_or_default() } else { right_element };
    jsx! {
        <div className={styles::linkFooter} data-flx="app.copy-link-section.link-footer">
            <p className={styles::linkSectionLabel} data-flx="app.copy-link-section.link-section-label">{label}</p>
            <Input readOnly={true} value={value} rightElement={right_element} data-flx="app.copy-link-section.input" {..rest} />
            {children}
        </div>
    }
}
