// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/textarea/TextareaButton.tsx

use css::TextareaButton as styles;
use icons::{Icon, IconRef, Weight};
use state::input::keybind_commands::KeybindCommand;
use state::input_keybind;
use ui::keybind_hint::{KeyCombo, TooltipWithKeybind};
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::LazyText;
use view::prelude::*;

#[component]
fn KeybindTooltip(label: Str, action: Option<KeybindCommand>, combo: Option<KeyCombo>) -> Node {
    let combo = combo.or_else(|| action.map(|action| input_keybind().get_by_action(action).combo));
    jsx! { <TooltipWithKeybind label={label} combo={combo} /> }
}

#[component]
pub fn TextareaButton(
    icon: IconRef,
    label: Str,
    disabled: bool,
    is_selected: Option<bool>,
    compact: bool,
    #[default(Weight::Regular)] icon_weight: Weight,
    class_name: Option<Str>,
    keybind_action: Option<KeybindCommand>,
    keybind_combo: Option<KeyCombo>,
    force_hover: bool,
    button_ref: Option<Ref<Option<HtmlElement>>>,
    #[rest] rest: Attrs,
) -> Node {
    let tooltip = with!((label) move |()| jsx! {
        <KeybindTooltip label={label.clone()} action={keybind_action} combo={keybind_combo.clone()} />
    });
    let class = cx![
        if compact { styles::buttonCompact } else { styles::button },
        (is_selected == Some(true)).then_some(styles::selected),
        force_hover.then_some(styles::contextMenuHover),
        class_name
    ];
    jsx! {
        <Tooltip text={LazyText::Make(Callback::new(tooltip))}>
            <FocusRing offset={-2} enabled={!disabled}>
                <button data-flx="channel.textarea.textarea-button.button-compact.click" {..rest} ref={button_ref} type="button"
                    aria-label={label} aria-pressed={is_selected.map(|on| if on { "true" } else { "false" })} disabled={disabled}
                    className={class}>
                    <Icon icon={icon} className={styles::icon} weight={icon_weight} data-flx="channel.textarea.textarea-button.icon" />
                </button>
            </FocusRing>
        </Tooltip>
    }
}
