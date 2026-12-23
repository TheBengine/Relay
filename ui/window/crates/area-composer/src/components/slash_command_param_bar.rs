// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/SlashCommandParamBar.tsx

use base::tr;
use css::{InputWrapper as wrapper_styles, SlashCommandParamBar as styles};
use editor::composer::slash_slot_focus::ActiveSlotInfo;
use icons::XCircleIcon;
use shared::controls::FLX;
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

/// What the part of a command under the caret means.
#[component]
pub fn SlashCommandParamBar(active_slot: ActiveSlotInfo, on_clear: Callback) -> Node {
    let (name, description): (Str, Str) = (Str::from(active_slot.option_name.to_string()), Str::from(active_slot.description.to_string()));
    let has_error = active_slot.is_required_error;
    let shows_description = !has_error && !description.is_empty();
    let box_class =
        cx![FLX, wrapper_styles::r#box, wrapper_styles::wrapperSides, wrapper_styles::roundedTop, wrapper_styles::noBottomBorder];
    jsx! {
        <flx-channel-slash-command-param-bar className={box_class}
            data-flx="channel.slash-command-param-bar.flx-channel-slash-command-param-bar">
            <flx-channel-slash-command-param-bar-body className={cx![FLX, styles::inner]} data-flx="channel.slash-command-param-bar.inner">
                <flx-channel-slash-command-param-bar-text className={cx![FLX, styles::text]} data-flx="channel.slash-command-param-bar.text">
                    <span className={styles::name} data-flx="channel.slash-command-param-bar.name">{name}</span>
                    {has_error.then(|| jsx! {
                        <span className={styles::requiredError} data-flx="channel.slash-command-param-bar.required-error">
                            {tr!("This option is required. Please provide a value.")}
                        </span>
                    })}
                    {shows_description.then(|| jsx! {
                        <span className={styles::description} data-flx="channel.slash-command-param-bar.description">
                            {description.clone()}
                        </span>
                    })}
                </flx-channel-slash-command-param-bar-text>
                <flx-channel-slash-command-param-bar-controls className={cx![FLX, styles::controls]}
                    data-flx="channel.slash-command-param-bar.controls">
                    <FocusRing offset={-2}>
                        <button type="button" className={styles::button} onClick={on_clear} aria-label={tr!("Clear command")}
                            data-flx="channel.slash-command-param-bar.button.clear">
                            <XCircleIcon className={styles::icon} data-flx="channel.slash-command-param-bar.icon" />
                        </button>
                    </FocusRing>
                </flx-channel-slash-command-param-bar-controls>
            </flx-channel-slash-command-param-bar-body>
            <flx-channel-slash-command-param-bar-separator className={cx![FLX, wrapper_styles::separator]}
                data-flx="channel.slash-command-param-bar.flx-channel-slash-command-param-bar-separator" />
        </flx-channel-slash-command-param-bar>
    }
}
