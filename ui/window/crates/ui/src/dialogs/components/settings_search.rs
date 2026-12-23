// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/components/SettingsSearch.tsx

use crate::components::form::Input;
use base::tr;
use css::SettingsSearch as styles;
use icons::{MagnifyingGlassIcon, Weight, XIcon};
use ui_base::focus_ring::FocusRing;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// Ctrl+F puts the cursor in it, and it keeps it while results come and go below.
#[component]
pub fn SettingsSearch(class_name: Option<Str>, placeholder: Option<Str>, value: Str, on_change: Callback<Str>) -> Node {
    let search_input = use_ref(|| None::<HtmlElement>);
    let should_maintain_focus = use_ref(|| false);
    let focus = move || {
        if let Some(input) = search_input.get() {
            let _ = input.focus();
        }
    };
    use_layout_effect(Always, move || {
        if let Some(input) = search_input.get().filter(|_| should_maintain_focus.get()) {
            let active = input.owner_document().and_then(|document| document.active_element());
            if active.as_ref() != Some(input.unchecked_ref()) {
                let _ = input.focus();
            }
        }
    });
    use_effect(value.clone(), move || {
        should_maintain_focus.get().then(|| {
            Frame::next(move |_| {
                if should_maintain_focus.get() {
                    focus();
                }
            })
        })
    });
    use_effect((), move || {
        Listener::with(&dom::document(), "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
            if (event.ctrl_key() || event.meta_key()) && event.key().eq_ignore_ascii_case("f") {
                event.prevent_default();
                event.stop_propagation();
                focus();
            }
        })
    });
    let changed = on_change.clone();
    let clear = move || {
        on_change.call(Str::default());
        focus();
    };
    let right_element = (!value.is_empty()).then(|| jsx! {
        <FocusRing offset={-2.0}>
            <button type="button" onClick={clear} className={styles::clearButton} aria-label={tr!("Clear search")}
                data-flx="app.settings-search.clear-button">
                <XIcon size={rem_from_px(14.0)} weight={Weight::Bold} data-flx="app.settings-search.x-icon" />
            </button>
        </FocusRing>
    });
    jsx! {
        <div className={cx![styles::container, class_name]} role="search" data-flx="app.settings-search.container">
            <div className={styles::inputContainer} data-flx="app.settings-search.input-container">
                <Input
                    ref={search_input}
                    type="text"
                    value={value}
                    className={styles::searchInput}
                    onChange={move |e: InputEvent| changed.call(e.value().into())}
                    onKeyDown={move |e: KeyboardEvent| {
                        if let Some(input) = search_input.get().filter(|_| e.key() == "Escape") {
                            let _ = input.blur();
                        }
                    }}
                    onFocus={move || should_maintain_focus.set(true)}
                    onBlur={move || should_maintain_focus.set(false)}
                    placeholder={placeholder.unwrap_or_else(|| tr!("Search settings…").into())}
                    aria-label={tr!("Search settings")}
                    leftIcon={jsx! {
                        <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="app.settings-search.magnifying-glass-icon" />
                    }}
                    rightElement={right_element}
                    data-flx="app.settings-search.input.query-change.text"
                />
            </div>
        </div>
    }
}
