// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/appearance_tab/{MessagesTab,ScalingTab}.tsx; its zoom level is only for
// Electron

use super::step_slider_row::{nearest, StepSliderRow};
use crate::settings_preview::SettingsMessages;
use crate::{set, set_user};
use base::time::local_number;
use base::tr;
use css::{AppearanceTab as tab_styles, MessagesTab as styles};
use state::user::locale_utils::get_formatting_locale;
use state::user::user_message_descriptors::{comfy_descriptor, dense_descriptor, space_between_message_groups_descriptor};
use state::user_settings;
use ui::components::form::Switch;
use ui::components::slider::{can_reset_slider_value, SliderResetIconButton};
use ui::radio_group::{RadioGroup, RadioOption};
use ui_base::accessibility::{accessibility, default_message_group_spacing, message_group_spacing_patch};
use view::prelude::*;

const DEFAULT_FONT_SIZE_PX: f64 = 16.0;
const SPACINGS: &[f64] = &[0.0, 4.0, 8.0, 16.0, 24.0];
const FONT_SIZES: &[f64] = &[12.0, 14.0, 15.0, 16.0, 18.0, 20.0, 24.0];

fn number(value: f64) -> Str {
    local_number(value, &get_formatting_locale(), "{}").into()
}
fn pixels(value: f64) -> Str {
    tr!("{value} pixels", value = number(value))
}

#[component]
pub fn AppearanceTabPreview() -> Node {
    let compact = user_settings().get_message_display_compact();
    let messages = vec![
        (tr!("This is how messages appear"), 0.0),
        (tr!("With different display modes available"), 1.0),
        (tr!("Customise the spacing and size"), 2.0),
        (tr!("Waiting for you to…"), 10.0),
        (tr!("… turn dense mode on. Nice!"), 11.0),
    ];
    let container = cx![
        tab_styles::previewContainer,
        if compact { tab_styles::previewContainerCompact } else { tab_styles::previewContainerCozy },
    ];
    jsx! {
        <div className={tab_styles::previewWrapper} data-flx="user.appearance-tab.messages-tab.messages-preview.div">
            <div className={container} data-flx="user.appearance-tab.messages-tab.messages-preview.div--2">
                <div className={tab_styles::previewMessagesContainer} key="appearance-messages-preview-scroller"
                    data-flx="user.appearance-tab.messages-tab.messages-preview.div--3">
                    <SettingsMessages channelId={1000000000000000031} channelName="fake-channel" messageId={1000000000000000040} messages={messages} />
                </div>
                <div className={tab_styles::previewOverlay} data-flx="user.appearance-tab.messages-tab.messages-preview.div--4" />
            </div>
        </div>
    }
}

#[component]
fn FontSizeTabContent() -> Node {
    let font_size = accessibility().font_size();
    let selected = nearest(FONT_SIZES, font_size);
    use_effect((font_size, selected), move || {
        if font_size != selected {
            set!(font_size: selected);
        }
    });
    let reset = can_reset_slider_value(font_size, DEFAULT_FONT_SIZE_PX, false).then(|| jsx! {
        <SliderResetIconButton canReset onReset={|| set!(font_size: DEFAULT_FONT_SIZE_PX)} ariaLabel={tr!("Reset font size")}
            dataFlx="user.appearance-tab.scaling-tab.reset-button.font-size" />
    });
    jsx! {
        <StepSliderRow label={tr!("Chat font size")} action={reset.into_node()} stops={FONT_SIZES} value={selected} defaultValue={DEFAULT_FONT_SIZE_PX}
            labelledStops={vec![12.0, DEFAULT_FONT_SIZE_PX, 24.0]} formatValue={|value: f64| Str::from(format!("{}px", number(value)))}
            formatAccessibleValue={pixels} onChange={|value: f64| set!(font_size: value)}
            dataFlx="user.appearance-tab.scaling-tab.font-size-tab-content" />
    }
}

#[component]
pub fn MessagesTabContent() -> Node {
    let compact = user_settings().get_message_display_compact();
    let spacing = accessibility().message_group_spacing_value(compact);
    let selected = nearest(SPACINGS, spacing);
    let usual = default_message_group_spacing(compact);
    let update = move |value: f64| accessibility().update_settings(message_group_spacing_patch(compact, value));
    use_effect((compact, spacing, selected), move || {
        if spacing != selected {
            update(selected);
        }
    });
    let reset = can_reset_slider_value(spacing, usual, false).then(|| jsx! {
        <SliderResetIconButton canReset onReset={move || update(usual)} ariaLabel={tr!("Reset spacing")}
            dataFlx="user.appearance-tab.messages-tab.messages-tab-content.reset-button.spacing" />
    });
    let modes = vec![
        RadioOption::new("false", comfy_descriptor()).desc(tr!("Spacious layout with clear visual separation between messages.")),
        RadioOption::new("true", dense_descriptor()).desc(tr!("Maximises visible messages with minimal spacing.")),
    ];
    jsx! {
        <>
            <div id="chat-font-scaling" data-flx="user.appearance-tab.messages-tab.messages-tab-content.font-size-anchor">
                <FontSizeTabContent />
            </div>
            <StepSliderRow label={space_between_message_groups_descriptor()} action={reset.into_node()} stops={SPACINGS} value={selected}
                defaultValue={usual} labelledStops={vec![0.0, usual, 24.0]}
                formatValue={|value: f64| Str::from(format!("{}px", number(value)))} formatAccessibleValue={pixels} onChange={update}
                dataFlx="user.appearance-tab.messages-tab.messages-tab-content.spacing" />
            <RadioGroup options={modes} value={Str::from(compact.to_string())} aria-label={tr!("Message display mode")}
                onChange={|value: Str| set_user!(message_display_compact: &*value == "true")}
                data-flx="user.appearance-tab.messages-tab.messages-tab-content.radio-group.update" />
            {compact.then(|| jsx! {
                <div className={styles::switchWrapper} data-flx="user.appearance-tab.messages-tab.messages-tab-content.switch-wrapper">
                    <Switch label={tr!("Hide user avatars")} value={!accessibility().show_user_avatars_in_compact_mode()}
                        onChange={|value: bool| set!(show_user_avatars_in_compact_mode: !value)}
                        data-flx="user.appearance-tab.messages-tab.messages-tab-content.switch.update" />
                </div>
            })}
        </>
    }
}
