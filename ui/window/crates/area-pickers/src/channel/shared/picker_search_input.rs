// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/shared/PickerSearchInput.tsx

use base::tr;
use css::PickerSearchInput as styles;
use icons::{ArrowLeftIcon, MagnifyingGlassIcon, Weight, XIcon};
use state::message_focus;
use ui::commands::modal_commands::has_modal_open;
use ui::components::form::Input;
use ui::state::context_menu::context_menu;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::state::keyboard_mode;
use ui_base::theme::rem_from_px;
use ui_base::utils::input_focus::{can_focus_textarea, is_quick_switcher_open, is_text_input_key_event, safe_focus};
use view::prelude::*;

const MODAL_KEYBOARD_SELECTOR: &str = r#"[role="dialog"], .modal-backdrop"#;

fn is_inside_modal(element: Option<&web::Element>) -> bool {
    element.is_some_and(|element| matches!(element.closest(MODAL_KEYBOARD_SELECTOR), Ok(Some(_))))
}

fn is_modal_keyboard_event(event: &web::KeyboardEvent) -> bool {
    event.composed_path().iter().any(|node| is_inside_modal(node.dyn_ref()))
        || is_inside_modal(dom::document().active_element().as_ref())
}

#[component]
pub fn PickerSearchInput(
    value: Str,
    on_change: Callback<Str>,
    placeholder: Option<Str>,
    input_ref: Ref<Option<HtmlElement>>,
    on_key_down: Option<Callback<KeyboardEvent>>,
    #[default(100)] max_length: u32,
    show_back_button: bool,
    on_back_button_click: Option<Callback>,
    controls_id: Option<Str>,
    active_descendant_id: Option<Str>,
) -> Node {
    let last_value = use_ref(|| value.clone());
    use_effect(value.clone(), with!((value) move || last_value.set(value)));
    use_effect((), move || {
        Timer::after(100, move || {
            if has_modal_open() {
                return;
            }
            if let Some(input) = input_ref.get() {
                safe_focus(&input, false);
            }
        })
    });
    use_effect(
        on_change.clone(),
        with!((on_change) move || {
            Listener::new(&dom::window(), "keydown", move |event: web::KeyboardEvent| {
                let Some(input) = input_ref.get() else { return };
                let has_focus = dom::document().active_element().as_ref() == Some(input.as_ref());
                if !can_focus_textarea(Some(&input)) || has_focus || is_quick_switcher_open() {
                    return;
                }
                let is_elsewhere = rx::untracked(|| {
                    context_menu().current().is_some()
                        || (keyboard_mode().enabled() && message_focus().focused_message_id().is_some())
                });
                if is_elsewhere || has_modal_open() || is_modal_keyboard_event(&event) || !is_text_input_key_event(&event) {
                    return;
                }
                if event.key() == "Dead" {
                    safe_focus(&input, true);
                    return;
                }
                event.prevent_default();
                safe_focus(&input, true);
                on_change.call(format!("{}{}", last_value.get(), event.key()).into());
            })
        }),
    );
    let combobox = controls_id.is_some();
    let clear = with!((on_change) move || on_change.call(Str::default()));
    let back = on_back_button_click.filter(|_| show_back_button);
    jsx! {
        <div className={styles::searchInputContainer} data-flx="channel.picker-search-input.search-input-container">
            {back.map(|back| jsx! {
                <FocusRing offset={Offset::all(-2.0)}>
                    <button type="button" className={styles::backButton} onClick={move || back.run()}
                        aria-label={tr!("Clear search")} data-flx="channel.picker-search-input.back-button">
                        <ArrowLeftIcon size={rem_from_px(20.0)} weight={Weight::Regular} className={css::DirectionalIcons::mirrored}
                            data-flx="channel.picker-search-input.arrow-left-icon" />
                    </button>
                </FocusRing>
            })}
            <Input ref={input_ref} value={value.clone()} placeholder={placeholder.unwrap_or(tr!("Search"))}
                onChange={with!((on_change) move |event: AnyEvent| on_change.call(event.value().into()))}
                onKeyDown={on_key_down} maxLength={max_length}
                role={combobox.then_some("combobox")} aria-expanded={combobox.then_some("true")}
                aria-autocomplete={combobox.then_some("list")} aria-controls={controls_id}
                aria-activedescendant={active_descendant_id.filter(|_| combobox)}
                className={styles::searchInput} data-autofocus=""
                leftIcon={jsx! {
                    <MagnifyingGlassIcon size={rem_from_px(18.0)} weight={Weight::Regular}
                        data-flx="channel.picker-search-input.magnifying-glass-icon" />
                }}
                rightElement={jsx! {
                    <div className={styles::rightElementContainer} data-flx="channel.picker-search-input.right-element-container">
                        {(!value.is_empty()).then(|| jsx! {
                            <button type="button" className={styles::clearButton} onClick={clear}
                                aria-label={tr!("Clear search")} data-flx="channel.picker-search-input.clear-button">
                                <XIcon size={rem_from_px(18.0)} weight={Weight::Bold} data-flx="channel.picker-search-input.x-icon" />
                            </button>
                        })}
                    </div>
                }}
                data-flx="channel.picker-search-input.search-input.change" />
        </div>
    }
}
