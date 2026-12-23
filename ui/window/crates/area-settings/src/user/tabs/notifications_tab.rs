// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/NotificationsTab.tsx and notifications_tab/{Notifications,
// MentionPreferenceTab,TextToSpeech}.tsx

//! Fluxer's own sounds and its push messages to phones are not in Relay; Relay's sounds stand in their place.

use super::said;
use crate::user::user_settings_modal::select_tab;
use base::constants::user_constants::mention_reply_preferences;
use base::{texts, tr};
use css::{Notifications as styles, TabInline, TextToSpeech as speech_styles};
use icons::{InfoIcon, Weight};
use serde_json::json;
use state::slots::RELAY_SOUNDS_SECTION;
use state::notification::notification::tts_notification_mode;
use state::notification::notification_utils::request_permission;
use state::user::user_commands;
use state::user::user_message_descriptors::{
    enable_unread_message_badge_descriptor, mention_preference_section_title_descriptor, text_to_speech_notifications_descriptor,
};
use state::{notification, users};
use ui::components::form::Switch;
use ui::dialogs::shared::{SettingsSection, SettingsTabContainer, SettingsTabContent};
use ui::radio_group::{RadioGroup, RadioOption};
use ui_base::accessibility::{accessibility, AccessibilityPatch};
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
fn General() -> Node {
    jsx! {
        <div className={styles::container} data-flx="user.notifications-tab.notifications.container">
            <div className={styles::switchesContainer} data-flx="user.notifications-tab.notifications.switches-container">
                <Switch label={tr!("Enable desktop notifications")}
                    description={tr!("Uses the OS notification centre. For per-channel/per-community controls, right-click a community icon and open notification settings.")}
                    value={notification().browser_notifications_enabled()}
                    onChange={|on: bool| if on { request_permission() } else { notification().set_browser_notifications_enabled(false) }}
                    data-flx="user.notifications-tab.notifications.switch.toggle-notifications" />
                <Switch label={enable_unread_message_badge_descriptor()} value={notification().unread_message_badge_enabled()}
                    onChange={|on: bool| notification().set_unread_message_badge_enabled(on)}
                    data-flx="user.notifications-tab.notifications.switch.toggle-unread-badge" />
            </div>
        </div>
    }
}

#[component]
fn MentionPreferenceTabContent() -> Node {
    let current = match users().current_user().map_or(0, |user| user.mention_flags) {
        mention_reply_preferences::PREFER_MENTION => "prefer_mention",
        mention_reply_preferences::PREFER_NO_MENTION => "prefer_no_mention",
        _ => "no_preference",
    };
    let change = |value: Str| {
        let mention_flags = match &*value {
            "prefer_mention" => mention_reply_preferences::PREFER_MENTION,
            "prefer_no_mention" => mention_reply_preferences::PREFER_NO_MENTION,
            _ => mention_reply_preferences::NO_PREFERENCE,
        };
        view::spawn(async move {
            if let Ok(mut updated) = user_commands::update(&json!({ "mention_flags": mention_flags })).await {
                updated.mention_flags = Some(mention_flags).into();
                users().handle_user_update(&updated, true);
            }
        });
    };
    let options = vec![
        RadioOption::new("no_preference", tr!("No preference"))
            .desc(tr!("Respect the sender's intent, with no warning when they toggle the @mention")),
        RadioOption::new("prefer_mention", tr!("Prefer @mention"))
            .desc(tr!("Default replies to @mention you, and warn the sender if they disable it")),
        RadioOption::new("prefer_no_mention", tr!("Prefer no @mention"))
            .desc(tr!("Default replies to omit the @mention, and warn the sender if they enable it")),
    ];
    jsx! {
        <RadioGroup value={Str::Static(current)} onChange={change} aria-label={tr!("Reply mention preference")} options={options}
            data-flx="user.notifications-tab.mention-preference-tab.mention-preference-tab-content.radio-group.change" />
    }
}

#[component]
fn TextToSpeech() -> Node {
    use tts_notification_mode::*;
    let options = vec![
        RadioOption::new(FOR_ALL_CHANNELS.to_string(), tr!("Every channel"))
            .desc(tr!("Let every incoming message be spoken, regardless of which channel is open.")),
        RadioOption::new(FOR_CURRENT_CHANNEL.to_string(), tr!("Active channel only"))
            .desc(tr!("Narrates only the channel you're viewing. Narration follows you between channels.")),
        RadioOption::new(NEVER.to_string(), tr!("Never automatically"))
            .desc(tr!("Remain silent unless someone runs /tts in the channel you're viewing.")),
    ];
    let change = |value: Str| {
        if let Ok(mode) = value.parse() {
            notification().set_tts_notification_mode(mode);
        }
    };
    jsx! {
        <div className={speech_styles::container} data-flx="user.notifications-tab.text-to-speech.container">
            <Switch label={tr!("Enable /tts speech playback")}
                description={tr!("Let /tts read your message aloud. Disabling the setting keeps those commands as regular text.")}
                value={accessibility().enable_tts_command()}
                onChange={|on: bool| accessibility().update_settings(AccessibilityPatch { enable_tts_command: Some(on), ..Default::default() })}
                data-flx="user.notifications-tab.text-to-speech.switch.toggle-tts-command" />
            <div className={speech_styles::helperCallout} data-flx="user.notifications-tab.text-to-speech.helper-callout">
                <InfoIcon size={rem_from_px(16.0)} weight={Weight::Fill} className={speech_styles::helperIcon}
                    data-flx="user.notifications-tab.text-to-speech.helper-icon" />
                <p className={speech_styles::helperText} data-flx="user.notifications-tab.text-to-speech.helper-text">
                    {said("Adjust playback speed in ")}
                    <button type="button" className={speech_styles::linkButton} onClick={|| select_tab(("accessibility", Some("tts".into())))}
                        data-flx="user.notifications-tab.text-to-speech.link-button.accessibility-link-click">
                        {said("Accessibility")}
                    </button>
                    {said(".")}
                </p>
            </div>
            <div className={speech_styles::narrationSection} data-flx="user.notifications-tab.text-to-speech.narration-section">
                <div className={speech_styles::narrationHeader} data-flx="user.notifications-tab.text-to-speech.narration-header">
                    <h3 className={speech_styles::narrationTitle} data-flx="user.notifications-tab.text-to-speech.narration-title">
                        {tr!("Automatic message narration")}
                    </h3>
                    <p className={speech_styles::narrationDescription} data-flx="user.notifications-tab.text-to-speech.narration-description">
                        {tr!("Converts incoming content to speech, regardless of whether it came from /tts.")}
                    </p>
                </div>
                <RadioGroup options={options} value={Str::from(notification().tts_notification_mode().to_string())} onChange={change}
                    aria-label={tr!("Speak all messages out loud")}
                    data-flx="user.notifications-tab.text-to-speech.radio-group.tts-notification-change" />
            </div>
        </div>
    }
}

#[component]
fn NotificationsSections(inline: bool) -> Node {
    // Of `useSoundSettings`: a sound that is being tried stops when the page is left.
    use_effect((), || || state::notification::sound::sound().stop_all_sounds());
    let about_speech = inline.then(|| tr!("Control speech commands and narration for incoming content."));
    jsx! {
        <>
            <SettingsSection id="notifications" title={texts::GENERAL}><General /></SettingsSection>
            <SettingsSection id="mention-preference" title={mention_preference_section_title_descriptor()}>
                <MentionPreferenceTabContent />
            </SettingsSection>
            {RELAY_SOUNDS_SECTION.call("sounds".into())}
            <SettingsSection id="text-to-speech" title={text_to_speech_notifications_descriptor()} description={about_speech.into_node()}>
                <TextToSpeech />
            </SettingsSection>
        </>
    }
}

#[component]
pub fn NotificationsTab() -> Node {
    jsx! {
        <SettingsTabContainer><SettingsTabContent><NotificationsSections /></SettingsTabContent></SettingsTabContainer>
    }
}

#[component]
pub fn NotificationsInlineContent() -> Node {
    jsx! {
        <div className={TabInline::container} data-flx="user.notifications-tab.inline.notifications-inline-content.container">
            <NotificationsSections inline />
        </div>
    }
}
