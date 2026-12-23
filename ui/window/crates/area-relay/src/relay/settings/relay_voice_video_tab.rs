// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/RelayVoiceVideoTab.tsx

//! The Voice & video page. Changes are heard in "Listen to Myself" at once and reach calls when they are saved.

use super::voice::call_sections::{ConnectionsSection, InGameSection, TroubleshootingSection};
use super::voice::input_mode_section::InputModeSection;
use super::voice::processing_sections::{ProcessingSection, VoiceChainSection};
use super::voice::quality_section::{DelayBar, QualitySection};
use super::voice::sounds_section::SoundsSection;
use super::voice::video_sections::{LanProfileSection, SquadsSection, VideoSection};
use super::voice::voice_sections::InputOutputSection;
use crate::relay::state::relay_audio_settings::relay_audio;
use host::relay;
use ui::dialogs::shared::{SettingsTabContainer, SettingsTabContent};
use ui::state::unsaved_changes::{unsaved_changes, TabData};
use view::prelude::*;

const TAB: &str = "voice_video";

#[component]
pub fn RelayVoiceVideoTab() -> Node {
    let audio = relay_audio();
    use_effect((), move || {
        audio.open();
        move || {
            unsaved_changes().clear_unsaved_changes(TAB);
            audio.close();
        }
    });
    let snapshot = audio.snapshot();
    let dirty = snapshot.as_ref().is_some_and(|snapshot| snapshot.dirty);
    let busy = audio.busy();
    use_effect((dirty, busy), move || {
        unsaved_changes().set_unsaved_changes(TAB, dirty);
        unsaved_changes().set_tab_data(TAB, TabData {
            on_save: Some(Callback::new(move |()| view::spawn(audio.save()))),
            on_reset: Some(Callback::new(move |()| audio.discard())),
            is_submitting: busy,
            ..TabData::default()
        });
    });
    if !relay::is_connected() {
        return super::not_connected("Voice settings are not available");
    }
    let (Some(snapshot), Some(catalog)) = (snapshot, audio.catalog()) else { return jsx! { <SettingsTabContainer /> } };
    jsx! {
        <SettingsTabContainer>
            <SettingsTabContent>
                <DelayBar snapshot={snapshot.clone()} />
                <InputOutputSection snapshot={snapshot.clone()} catalog={catalog.clone()} />
                <InputModeSection snapshot={snapshot.clone()} catalog={catalog.clone()} />
                <ProcessingSection snapshot={snapshot.clone()} catalog={catalog.clone()} />
                <VoiceChainSection snapshot={snapshot.clone()} catalog={catalog.clone()} />
                <QualitySection snapshot={snapshot.clone()} catalog={catalog.clone()} />
                <InGameSection snapshot={snapshot.clone()} catalog={catalog} />
                <SquadsSection />
                <ConnectionsSection snapshot={snapshot} />
                <LanProfileSection />
                <VideoSection />
                // The menu scrolls to this name.
                <SoundsSection id="in-call-behavior" />
                <TroubleshootingSection />
            </SettingsTabContent>
        </SettingsTabContainer>
    }
}
