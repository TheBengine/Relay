// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/CopyLinkSection.tsx

use base::tr;
use css::CopyLinkSection as styles;
use std::future::Future;
use std::pin::Pin;
use ui::components::form::Input;
use ui::Button;
use view::Timer;
use view::prelude::*;

/// `on_copy` answers whether it was copied.
#[component]
pub fn CopyLinkSection(
    label: Node,
    value: Str,
    placeholder: Option<Str>,
    on_copy: Option<Callback<(), Pin<Box<dyn Future<Output = bool>>>>>,
    copy_disabled: bool,
    right_element: Node,
    children: Node,
) -> Node {
    let copied = use_state(|| false);
    let timer = use_ref(|| None::<Timer>);
    use_effect(value.clone(), with!((value) move || {
        if value.is_empty() {
            copied.set(false);
        }
    }));
    let right = if !right_element.is_empty() {
        right_element
    } else if let Some(on_copy) = on_copy {
        let copy = move || {
            let copying = on_copy.call(());
            view::spawn(async move {
                if copying.await {
                    copied.set(true);
                    timer.set(Some(Timer::after(3000, move || copied.set(false))));
                }
            });
        };
        jsx! {
            <Button compact={true} fitContent={true} onClick={copy} disabled={value.is_empty() || copy_disabled} data-flx="app.copy-link-section.button.copy">
                {if copied.get() { tr!("Copied") } else { tr!("Copy") }}
            </Button>
        }
    } else {
        Node::Empty
    };
    jsx! {
        <div className={styles::linkFooter} data-flx="app.copy-link-section.link-footer">
            <p className={styles::linkSectionLabel} data-flx="app.copy-link-section.link-section-label">{label}</p>
            <Input readOnly={true} value={value} placeholder={placeholder} rightElement={right} data-flx="app.copy-link-section.input" />
            {children}
        </div>
    }
}
