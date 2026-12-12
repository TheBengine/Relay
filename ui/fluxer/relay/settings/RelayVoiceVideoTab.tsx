// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay's Voice & video settings tab. It replaces Fluxer's own tab in the
// registry (relay-patch in DesktopSettingsTabs.ts), because Relay's audio
// runs in Rust and has many more choices than Fluxer's browser audio.
// Layout follows Fluxer's tab: one scrolling page of SettingsSections,
// advanced ones folded. Saving uses Fluxer's unsaved-changes banner, which
// matches Relay's "Save changes" model: edits are heard live in Listen to
// Myself and reach calls only when saved.

import {SettingsTabContainer, SettingsTabContent} from '@app/features/app/components/dialogs/shared/SettingsTabLayout';
import * as UnsavedChangesCommands from '@app/features/ui/commands/UnsavedChangesCommands';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import type React from 'react';
import {useEffect} from 'react';
import {RelayHost} from '../host/RelayHost';
import RelayAudio from '../state/RelayAudioSettings';
import {
	ConnectionsSection,
	DelayBar,
	InGameSection,
	InputModeSection,
	InputOutputSection,
	ProcessingSection,
	QualitySection,
	TroubleshootingSection,
	VoiceChainSection,
} from './voice/VoiceSections';
import {LanProfileSection, SoundsSection, SquadsSection, VideoSection} from './voice/VideoSections';

/** Fluxer's tab id for Voice & video; the unsaved banner is keyed by it. */
const TAB_ID = 'voice_video';

const RelayVoiceVideoTab: React.FC = observer(() => {
	useEffect(() => {
		void RelayAudio.open();
		return () => {
			UnsavedChangesCommands.clearUnsavedChanges(TAB_ID);
			void RelayAudio.close();
		};
	}, []);
	useEffect(() => {
		UnsavedChangesCommands.setUnsavedChanges(TAB_ID, RelayAudio.dirty);
		UnsavedChangesCommands.setTabData(TAB_ID, {
			onSave: () => void RelayAudio.save(),
			onReset: () => void RelayAudio.discard(),
			isSubmitting: RelayAudio.busy,
		});
	}, [RelayAudio.dirty, RelayAudio.busy]);

	const {snapshot, catalog} = RelayAudio;
	if (!RelayHost.connected) {
		return (
			<SettingsTabContainer>
				<WarningAlert title={<Trans>Voice settings are not available</Trans>}>
					<Trans>This window is not connected to Relay.</Trans>
				</WarningAlert>
			</SettingsTabContainer>
		);
	}
	if (!snapshot || !catalog) return <SettingsTabContainer>{null}</SettingsTabContainer>;
	const props = {snapshot, catalog};
	return (
		<SettingsTabContainer data-flx="relay.voice-video-tab.container">
			<SettingsTabContent data-flx="relay.voice-video-tab.content">
				<DelayBar snapshot={snapshot} />
				<InputOutputSection {...props} />
				<InputModeSection {...props} />
				<ProcessingSection {...props} />
				<VoiceChainSection {...props} />
				<QualitySection {...props} />
				<InGameSection {...props} />
				<SquadsSection />
				<ConnectionsSection {...props} />
				<LanProfileSection />
				<VideoSection />
				{/* Fluxer's sidebar lists Audio, Video and In-call behaviour under
				    this tab and scrolls to the sections with those ids, so the
				    matching Relay sections carry them. */}
				<SoundsSection id="in-call-behavior" />
				<TroubleshootingSection />
			</SettingsTabContent>
		</SettingsTabContainer>
	);
});

export default RelayVoiceVideoTab;
