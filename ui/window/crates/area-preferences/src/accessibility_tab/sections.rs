// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/accessibility_tab/{VisualTab,KeyboardTab,AnimationTab,MotionTab}.tsx

use crate::{said, set};
use base::tr;
use css::{AnimationTab as animation_styles, VisualTab as visual_styles};
use state::user::locale_utils::get_formatting_locale;
use state::user::settings_utils::settings_visibility::should_show_direct_message_settings;
use state::user::user_message_descriptors as texts;
use ui::components::form::Switch;
use ui::components::slider::{can_reset_slider_value, Slider, SliderResetIconButton};
use ui::dialogs::shared::SettingsTabSection;
use ui::radio_group::{RadioGroup, RadioOption};
use ui::utils::percentage_formatting::format_rounded_percentage;
use ui_base::accessibility::{
    accessibility, motion_preferences, request_animate_emoji, request_animate_stickers, request_gif_auto_play, DmMessagePreviewMode,
    StickerAnimation,
};
use view::prelude::*;

#[component]
pub fn VisualTabContent() -> Node {
    use DmMessagePreviewMode::*;
    let flx = |part: &str| format!("user.accessibility-tab.visual-tab.visual-tab-content.{part}");
    let saturation = accessibility().saturation_factor() * 100.0;
    let percentage = |value: f64| format_rounded_percentage(&get_formatting_locale(), value).into_node();
    let modes = [All, UnreadOnly, None];
    let options = vec![
        RadioOption::new("0", tr!("All messages")).desc(tr!("Show message previews for all DM conversations")),
        RadioOption::new("1", tr!("Unread DMs only")).desc(tr!("Only show message previews for DMs with unread messages")),
        RadioOption::new("2", texts::summary_none_descriptor()).desc(tr!("Don't show message previews in the DM list")),
    ];
    let change_previews = move |value: Str| {
        if let Some(mode) = value.parse::<usize>().ok().and_then(|index| modes.get(index)) {
            set!(dm_message_preview_mode: *mode);
        }
    };
    jsx! {
        <>
            <div className={visual_styles::sliderSection} data-flx={flx("slider-section")}>
                <div className={visual_styles::sliderHeader} data-flx={flx("slider-header")}>
                    <div className={visual_styles::sliderTitleRow} data-flx={flx("slider-title-row")}>
                        <label htmlFor="saturation" className={visual_styles::sliderLabel} data-flx={flx("slider-label")}>{said("Saturation")}</label>
                        <SliderResetIconButton canReset={can_reset_slider_value(saturation, 100.0, false)} onReset={|| set!(saturation_factor: 1.0)}
                            ariaLabel={tr!("Reset slider to default value")} dataFlx={flx("reset-button.saturation")} />
                    </div>
                </div>
                <Slider defaultValue={saturation} factoryDefaultValue={100.0} minValue={0.0} maxValue={100.0} step={1.0}
                    markers={(0..=10).map(|step| f64::from(step) * 10.0).collect::<Vec<_>>()} stickToMarkers={false}
                    onMarkerRender={percentage} onValueRender={percentage} onValueChange={|value: f64| set!(saturation_factor: value / 100.0)}
                    data-flx={flx("slider")} />
            </div>
            <Switch label={texts::always_underline_links_descriptor()} value={accessibility().always_underline_links()}
                onChange={|on: bool| set!(always_underline_links: on)} data-flx={flx("switch.update")} />
            <Switch label={tr!("Dim strikethrough text")} value={accessibility().dim_strikethrough_text()}
                onChange={|on: bool| set!(dim_strikethrough_text: on)} data-flx={flx("switch.update--2")} />
            {should_show_direct_message_settings().then(|| jsx! {
                <SettingsTabSection title={said("DM message previews")}>
                    <RadioGroup options={options} value={Str::from((accessibility().dm_message_preview_mode() as u32).to_string())}
                        onChange={change_previews} aria-label={tr!("DM message preview mode")} data-flx={flx("radio-group.update")} />
                </SettingsTabSection>
            })}
        </>
    }
}

#[component]
pub fn KeyboardTabContent() -> Node {
    let flx = |number: &str| format!("user.accessibility-tab.keyboard-tab.keyboard-tab-content.switch.update{number}");
    jsx! {
        <>
            <Switch label={texts::show_focus_ring_on_chat_textarea_descriptor()} value={accessibility().show_textarea_focus_ring()}
                onChange={|on: bool| set!(show_textarea_focus_ring: on)} data-flx={flx("")} />
            <Switch label={texts::show_context_menu_shortcuts_descriptor()} value={accessibility().show_context_menu_shortcuts()}
                onChange={|on: bool| set!(show_context_menu_shortcuts: on)} data-flx={flx("--3")} />
            <Switch label={texts::confirm_before_starting_calls_descriptor()} value={accessibility().confirm_before_starting_calls()}
                onChange={|on: bool| set!(confirm_before_starting_calls: on)} data-flx={flx("--4")} />
        </>
    }
}

#[component]
pub fn AnimationTabContent() -> Node {
    let flx = |part: &str| format!("user.accessibility-tab.animation-tab.animation-tab-content.{part}");
    let motion = motion_preferences().model();
    let playing = || tr!("Playing despite reduced motion.");
    let emoji = if motion.emoji_overrides_reduced_motion {
        Some(playing())
    } else {
        motion.reduced_motion.then(|| tr!("Paused by reduced motion. Turn on to keep animated emojis playing."))
    };
    let gif = if motion.gif_overrides_reduced_motion {
        Some(playing())
    } else {
        motion.reduced_motion.then(|| tr!("Paused by reduced motion. Turn on to keep GIFs playing."))
    };
    let sticker = if motion.sticker_overrides_reduced_motion {
        Some(tr!("Always animating despite reduced motion."))
    } else {
        motion.reduced_motion.then(|| {
            tr!("With reduced motion on, stickers only animate on interaction. Choose \"Always animate\" to override.")
        })
    };
    let options = vec![
        RadioOption::new("0", tr!("Always animate")).desc(tr!("Stickers will always animate")),
        RadioOption::new("1", tr!("Animate on interaction")).desc(tr!("Stickers will animate when you hover or interact with them")),
        RadioOption::new("2", tr!("Never animate")).desc(tr!("Stickers will never animate")),
    ];
    let change_stickers = |value: Str| {
        if let Some(value) = value.parse().ok().and_then(StickerAnimation::from_number) {
            request_animate_stickers(value);
        }
    };
    jsx! {
        <>
            {motion.reduced_motion.then(|| jsx! {
                <p className={animation_styles::reducedMotionNote} data-flx={flx("reduced-motion-note")}>
                    {tr!("Reduced motion is on, so content animations are paused by default. You can still turn any of these back on to keep them playing.")}
                </p>
            })}
            <Switch label={tr!("Play animated emojis")} description={emoji.into_node()} value={motion.effective_animate_emoji}
                onChange={request_animate_emoji} data-flx={flx("switch")} />
            <Switch label={tr!("Automatically play GIFs when {productName} is focused", productName = "Relay")} description={gif.into_node()}
                value={motion.effective_gif_auto_play} onChange={request_gif_auto_play} data-flx={flx("switch--2")} />
            <Switch label={tr!("Play GIFs in the GIF picker")}
                description={tr!("When off, GIFs in the picker show a still frame until you hover over them.")}
                value={accessibility().animate_gif_picker()} onChange={|on: bool| set!(animate_gif_picker: on)}
                data-flx={flx("switch--gif-picker")} />
            <div className={animation_styles::radioSection} data-flx={flx("radio-section")}>
                <div className={animation_styles::radioHeader} data-flx={flx("radio-header")}>
                    <div className={animation_styles::radioLabel} data-flx={flx("radio-label")}>{said("Sticker animations")}</div>
                    {sticker.map(|text| jsx! {
                        <p className={animation_styles::radioDescription} data-flx={flx("radio-description")}>{text}</p>
                    })}
                </div>
                <RadioGroup aria-label={tr!("Sticker animation preference")} options={options}
                    value={Str::from((motion.effective_animate_stickers as u32).to_string())} onChange={change_stickers}
                    data-flx={flx("radio-group")} />
            </div>
        </>
    }
}

#[component]
pub fn MotionTabContent() -> Node {
    let flx = |number: &str| format!("user.accessibility-tab.motion-tab.motion-tab-content.switch.update{number}");
    let is_synced = accessibility().sync_reduced_motion_with_system();
    let is_reduced = accessibility().use_reduced_motion();
    let mut description = if is_synced {
        tr!("Disable animations and transitions. Currently controlled by your system setting.")
    } else {
        tr!("Disable animations and transitions throughout the app.")
    };
    if is_reduced {
        description =
            format!("{description} {}", tr!("Animated emojis, GIFs and stickers stay under your control in the Animation tab.")).into();
    }
    jsx! {
        <>
            <Switch label={texts::sync_reduced_motion_setting_with_system_descriptor()}
                description={tr!("Use this device's system reduced motion preference, or customise it below.")} value={is_synced}
                onChange={|on: bool| set!(sync_reduced_motion_with_system: on)} data-flx={flx("")} />
            <Switch label={tr!("Reduce motion")} description={description}
                value={if is_synced { is_reduced } else { accessibility().reduced_motion_override().unwrap_or(false) }} disabled={is_synced}
                onChange={|on: bool| set!(reduced_motion_override: Some(on))} data-flx={flx("--2")} />
            <Switch label={texts::stay_fully_interactive_when_unfocused_descriptor()}
                description={texts::keep_animations_gif_playback_hover_effects_and_tooltips_descriptor()}
                value={accessibility().stay_interactive_when_unfocused()} onChange={|on: bool| set!(stay_interactive_when_unfocused: on)}
                data-flx={flx("--3")} />
        </>
    }
}
