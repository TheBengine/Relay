// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/AccessibilityTab.tsx

mod sections;

use crate::appearance::nearest;
use crate::set;
use crate::settings_preview::SettingsMessages;
use base::constants::status_constants::status_types;
use base::time::local_number;
use base::tr;
use css::{AccessibilityTab as styles, TabInline};
use icons::{PauseIcon, PlayIcon, Weight};
use sections::*;
use shared::avatars::MockAvatar;
use shared::tts;
use state::user::locale_utils::get_formatting_locale;
use state::user::user_message_descriptors as texts;
use ui::combobox::{resolve_nearest_numeric_option, ComboboxOption, CompactComboboxRow, CompactComboboxWidth};
use ui::components::form::Switch;
use ui::dialogs::shared::{SettingsSection, SettingsTabContainer, SettingsTabContent};
use ui::Button;
use ui_base::accessibility::accessibility;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const SPEECH_RATES: &[f64] = &[0.1, 0.5, 1.0, 1.5, 2.0];

#[component]
fn AccessibilityTabPreview() -> Node {
    let message = tr!("This shows how links appear: {linkPreviewExampleUrl}", linkPreviewExampleUrl = "https://example.com");
    let avatar = |status: &'static str| jsx! {
        <MockAvatar size={32.0} status={status} data-flx="user.accessibility-tab.accessibility-tab-preview.mock-avatar" />
    };
    jsx! {
        <div className={styles::previewWrapper} data-flx="user.accessibility-tab.accessibility-tab-preview.preview-wrapper">
            <div className={styles::previewContainer} data-flx="user.accessibility-tab.accessibility-tab-preview.preview-container">
                <div className={styles::previewActionsRow} data-flx="user.accessibility-tab.accessibility-tab-preview.preview-actions-row">
                    <Button small onClick={|| {}} data-flx="user.accessibility-tab.accessibility-tab-preview.button">{tr!("Preview button")}</Button>
                    <div className={styles::previewAvatarsRow} data-flx="user.accessibility-tab.accessibility-tab-preview.preview-avatars-row">
                        {avatar(status_types::ONLINE)}{avatar(status_types::DND)}{avatar(status_types::IDLE)}
                    </div>
                </div>
                <div className={styles::previewMessageContainer} data-flx="user.accessibility-tab.accessibility-tab-preview.preview-message-container">
                    <SettingsMessages channelId={1000000000000000051} channelName="accessibility-preview" messageId={1000000000000000052}
                        messages={vec![(message, 0.0)]} usernameColor="#e91e63" />
                </div>
            </div>
        </div>
    }
}

#[component]
fn TtsTabContent() -> Node {
    let rate = accessibility().tts_rate();
    let selected = nearest(SPEECH_RATES, rate);
    let is_speaking = use_state(|| false);
    let failed = use_state(|| false);
    let has_speech = tts::is_supported();
    let is_disabled = !has_speech || failed.get();
    let options = SPEECH_RATES.iter().map(|rate| {
        let shown = local_number(*rate, &get_formatting_locale(), r#"{"minimumFractionDigits":1,"maximumFractionDigits":1}"#);
        ComboboxOption::new(rate.to_string(), format!("x{shown}"))
    });
    let change = move |rate: f64| {
        set!(tts_rate: rate);
        if is_speaking.get() {
            tts::stop();
            is_speaking.set(false);
        }
    };
    use_effect((rate, selected), move || {
        if rate != selected {
            change(selected);
        }
    });
    use_effect((), || Cleanup::new(tts::stop));
    let toggle = move || {
        if is_speaking.get() {
            tts::stop();
            is_speaking.set(false);
        } else if !is_disabled {
            is_speaking.set(true);
            tts::speak(&texts::doc_i_m_from_the_future_i_came_descriptor(), Some(rate), Callback::new(move |went_well: bool| {
                failed.set(!went_well);
                is_speaking.set(false);
            }));
        }
    };
    let description = if !has_speech {
        tr!("Speech synthesis is unavailable in your browser.")
    } else if failed.get() {
        tr!("Speech playback failed. Try again, or check that audio output is working.")
    } else {
        tr!("Hear the sample line spoken at your chosen speed.")
    };
    let size = rem_from_px(16.0);
    let icon = if is_speaking.get() {
        jsx! { <PauseIcon size={size} weight={Weight::Fill} data-flx="user.accessibility-tab.accessibility-tts-tab-content.pause-icon" /> }
    } else {
        jsx! { <PlayIcon size={size} weight={Weight::Fill} data-flx="user.accessibility-tab.accessibility-tts-tab-content.play-icon" /> }
    };
    jsx! {
        <div className={styles::ttsSection} data-flx="user.accessibility-tab.accessibility-tts-tab-content.tts-section">
            <CompactComboboxRow label={tr!("Speech playback speed").into_node()} description={tr!("Choose a speed for spoken text.").into_node()}
                value={Str::from(selected.to_string())} options={options.collect::<Vec<_>>()}
                onChange={move |value: Option<Str>| {
                    if let Some(rate) = value.and_then(|value| value.parse().ok()) {
                        change(rate);
                    }
                }}
                autoSelectValueFromInput={|(input, options): (Str, Vec<ComboboxOption>)| resolve_nearest_numeric_option(&input, &options)}
                controlWidth={CompactComboboxWidth::Small} dataFlx="user.accessibility-tab.accessibility-tts-tab-content.select.tts-rate" />
            <div className={styles::ttsPreviewRow} data-flx="user.accessibility-tab.accessibility-tts-tab-content.tts-preview-row">
                <Button className={styles::ttsPreviewButton} leftIcon={icon} onClick={toggle} disabled={!is_speaking.get() && is_disabled} small
                    data-flx="user.accessibility-tab.accessibility-tts-tab-content.tts-preview-button.preview-toggle">
                    {if is_speaking.get() { tr!("Silence sample") } else { tr!("Play sample") }}
                </Button>
                <p className={styles::ttsPreviewDescription} data-flx="user.accessibility-tab.accessibility-tts-tab-content.tts-preview-description">
                    {description}
                </p>
            </div>
        </div>
    }
}

#[component]
fn AccessibilitySections() -> Node {
    jsx! {
        <>
            <SettingsSection id="visual" title={texts::visual_descriptor()}><VisualTabContent /></SettingsSection>
            <SettingsSection id="screen-reader" title={tr!("Screen reader")}>
                <Switch label={texts::announce_new_messages_descriptor()}
                    description={tr!("Let screen readers announce new messages as they arrive in the open channel. Notification sounds are unaffected.")}
                    value={accessibility().screen_reader_announce_new_messages()}
                    onChange={|on: bool| set!(screen_reader_announce_new_messages: on)}
                    data-flx="user.accessibility-tab.accessibility-screen-reader-tab-content.switch.update" />
            </SettingsSection>
            <SettingsSection id="tts" title={tr!("Text-to-speech")}><TtsTabContent /></SettingsSection>
            <SettingsSection id="keyboard" title={tr!("Keyboard")}><KeyboardTabContent /></SettingsSection>
            <SettingsSection id="animation" title={tr!("Animation")}><AnimationTabContent /></SettingsSection>
            <SettingsSection id="motion" title={tr!("Motion")}><MotionTabContent /></SettingsSection>
        </>
    }
}

#[component]
pub fn AccessibilityTab() -> Node {
    jsx! {
        <SettingsTabContainer>
            <AccessibilityTabPreview />
            <SettingsTabContent><AccessibilitySections /></SettingsTabContent>
        </SettingsTabContainer>
    }
}

#[component]
pub fn AccessibilityInlineContent() -> Node {
    jsx! {
        <div className={TabInline::container} data-flx="user.accessibility-tab.accessibility-inline-content.div"><AccessibilitySections /></div>
    }
}
