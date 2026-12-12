// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay's Encryption tab (inventory rows R1-R9), a new user-settings tab
// registered by a relay-patch in SettingsConstants.tsx. Fluxer has no
// end-to-end encryption, so nothing of Fluxer's is replaced. Subtabs
// `relay-e2ee-people`, `relay-e2ee-devices` and `relay-e2ee-backup` let other
// screens open it at one section (RelayScreens.openEncryption).

import {SettingsTabContainer, SettingsTabContent} from '@app/features/app/components/dialogs/shared/SettingsTabLayout';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import type React from 'react';
import {useEffect, useState} from 'react';
import {Note} from '../components/RelayControls';
import {RelayHost} from '../host/RelayHost';
import RelayE2ee from '../state/RelayEncryption';
import {BackupSection} from './encryption/BackupSection';
import {
	AdvancedSection,
	OwnCodeSection,
	PeopleSection,
	ProtectionSection,
	SummarySection,
} from './encryption/EncryptionSections';

export const TAB_ID = 'relay_encryption';

const RelayEncryptionTab: React.FC<{initialSubtab?: string}> = observer(({initialSubtab}) => {
	const [showOwnCode, setShowOwnCode] = useState(false);
	useEffect(() => {
		void RelayE2ee.open();
		return () => RelayE2ee.close();
	}, []);
	useEffect(() => {
		if (!initialSubtab) return;
		requestAnimationFrame(() => document.getElementById(initialSubtab)?.scrollIntoView({block: 'start'}));
	}, [initialSubtab, RelayE2ee.status]);

	if (!RelayHost.connected) {
		return (
			<SettingsTabContainer>
				<WarningAlert title={<Trans>Encryption settings are not available</Trans>}>
					<Trans>This window is not connected to Relay.</Trans>
				</WarningAlert>
			</SettingsTabContainer>
		);
	}
	const status = RelayE2ee.status;
	if (!status) return <SettingsTabContainer>{null}</SettingsTabContainer>;
	if (!status.connected) {
		return (
			<SettingsTabContainer data-flx="relay.e2ee-tab.container">
				<SettingsTabContent>
					<Note>{status.heading}</Note>
					<WarningAlert title={<Trans>Connect to check your devices</Trans>}>
						<Trans>Join a community to confirm people and devices. You can still open a saved history backup below.</Trans>
					</WarningAlert>
					<BackupSection defaultExpanded />
				</SettingsTabContent>
			</SettingsTabContainer>
		);
	}
	return (
		<SettingsTabContainer data-flx="relay.e2ee-tab.container">
			<SettingsTabContent data-flx="relay.e2ee-tab.content">
				<Note>{status.heading}</Note>
				{status.open_mode && <ProtectionSection />}
				<SummarySection onShowOwnCode={() => setShowOwnCode(true)} />
				{!status.open_mode && <ProtectionSection />}
				<PeopleSection />
				<OwnCodeSection key={String(showOwnCode)} open={showOwnCode} />
				<BackupSection defaultExpanded={initialSubtab === 'relay-e2ee-backup'} />
				<AdvancedSection />
			</SettingsTabContent>
		</SettingsTabContainer>
	);
});

export default RelayEncryptionTab;
