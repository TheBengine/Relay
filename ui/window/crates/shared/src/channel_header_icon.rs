// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_header_components/ChannelHeaderIcon.tsx

use css::ChannelHeader as styles;
use icons::{Icon, IconRef, Weight};
use state::input::keybind_commands::KeybindCommand;
use state::input_keybind;
use ui::keybind_hint::TooltipWithKeybind;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

/// A round button of a header. It can stand in a `Popout`: what that adds arrives in `rest`.
#[component]
pub fn ChannelHeaderIcon(
    icon: IconRef,
    icon_weight: Option<Weight>,
    label: Str,
    tooltip_hint: Option<Str>,
    is_selected: bool,
    disabled: bool,
    keybind_action: Option<KeybindCommand>,
    class_name: Option<Str>,
    #[rest] mut rest: Attrs,
) -> Node {
    let has_popup = rest.get("aria-haspopup").is_some();
    let aria_pressed = (!has_popup && is_selected).then_some(true);
    let on_click = rest.take_handler("click").filter(|_| !disabled);
    let tooltip_text = with!((label, tooltip_hint) move || {
        let combo = keybind_action.map(|action| input_keybind().get_by_action(action).combo);
        jsx! { <TooltipWithKeybind label={label.clone()} hint={tooltip_hint.clone()} combo={combo} /> }
    });
    let button = jsx! {
        <FocusRing offset={-2} enabled={!disabled}>
            <button
                data-flx="channel.channel-header-components.channel-header-icon.icon-button.undefined"
                aria-pressed={aria_pressed}
                {..rest}
                type="button"
                className={cx![if is_selected { styles::iconButtonSelected } else { styles::iconButtonDefault }, class_name]}
                aria-label={label}
                aria-description={tooltip_hint}
                onClick={on_click}
                disabled={disabled}
                style={style! { "opacity" => if disabled { 0.5 } else { 1.0 }, "cursor" => if disabled { "not-allowed" } else { "pointer" } }}
            >
                <Icon icon={icon} weight={icon_weight} className={styles::buttonIcon}
                    data-flx="channel.channel-header-components.channel-header-icon.button-icon" />
            </button>
        </FocusRing>
    };
    let button = if disabled {
        jsx! {
            <div style={style! { "display" => "inline-flex" }} data-flx="channel.channel-header-components.channel-header-icon.div">
                {button}
            </div>
        }
    } else {
        button
    };
    jsx! { <Tooltip text={tooltip_text} position={TooltipPosition::Bottom}>{button}</Tooltip> }
}
