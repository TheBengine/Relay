// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay's Connections tab (R37, R38): saved self-hosted communities and how
// Relay connects for new invitations. A new tab in the App settings group
// (relay-patch in SettingsConstants.tsx). "Add a community" opens the
// Rust-driven join flow (R39), which also handles relay:// links (R40).

import {SettingsSection} from '@app/features/app/components/dialogs/shared/SettingsSection';
import {SettingsTabContainer, SettingsTabContent} from '@app/features/app/components/dialogs/shared/SettingsTabLayout';
import {Button} from '@app/features/ui/button/Button';
import {Switch} from '@app/features/ui/components/form/FormSwitch';
import {RadioGroup} from '@app/features/ui/radio_group/RadioGroup';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import type React from 'react';
import {useCallback, useEffect, useState} from 'react';
import {FieldError, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../host/RelayHost';
import type {RelayMethod} from '../host/methods';
import {RelayScreens} from '../screens';

interface ConnectionState {
	mode: string;
	modes: Array<{value: string; label: string; explanation: string; available: boolean}>;
	allow_plain_public_login: boolean;
	saved_choice_unavailable: boolean;
}

interface Communities {
	communities: Array<{url: string; server_id: string; name: string; username: string; connected: boolean; account_free: boolean}>;
}

const RelayConnectionsTab: React.FC = observer(() => {
	const [connection, setConnection] = useState<ConnectionState | null>(null);
	const [communities, setCommunities] = useState<Communities | null>(null);
	const [error, setError] = useState<RelayError | null>(null);

	const reload = useCallback(() => {
		Promise.all([RelayHost.call<ConnectionState>('connection.get'), RelayHost.call<Communities>('communities.list')])
			.then(([c, list]) => {
				setConnection(c);
				setCommunities(list);
			})
			.catch(setError);
	}, []);
	useEffect(() => {
		reload();
		const stop = RelayHost.subscribe('connection', reload);
		return stop;
	}, [reload]);

	const run = (method: RelayMethod, params: Record<string, unknown>) => {
		setError(null);
		RelayHost.call(method, params).then(reload).catch(setError);
	};

	if (!RelayHost.connected) {
		return (
			<SettingsTabContainer>
				<WarningAlert title={<Trans>Connection settings are not available</Trans>}>
					<Trans>This window is not connected to Relay.</Trans>
				</WarningAlert>
			</SettingsTabContainer>
		);
	}
	return (
		<SettingsTabContainer data-flx="relay.connections-tab.container">
			<SettingsTabContent>
				<Note>
					<Trans>How Relay connects, and your saved self-hosted communities.</Trans>
				</Note>
				<SettingsSection
					id="relay-connections-communities"
					title={<Trans>Your communities</Trans>}
					description={<Trans>Manage the servers you have joined.</Trans>}
				>
					<div className={styles.list}>
						{communities?.communities.length === 0 && (
							<Note>
								<Trans>Your joined communities will appear here.</Trans>
							</Note>
						)}
						{communities?.communities.map((community) => (
							<div key={community.url} className={styles.listRow} data-flx="relay.connections.community">
								<div className={styles.listRowMain}>
									<span className={styles.listRowTitle}>{community.name}</span>
									<span className={styles.listRowMeta}>{community.account_free ? 'Account-free connection' : community.url}</span>
								</div>
								{community.connected ? (
									<span className={styles.badgeGood}>
										<Trans>Connected</Trans>
									</span>
								) : (
									<Button small variant="secondary" onClick={() => run('communities.switch', {url: community.url})}>
										<Trans>Switch</Trans>
									</Button>
								)}
							</div>
						))}
						<div className={styles.row}>
							<Button small onClick={() => void RelayScreens.openFlow('join')} data-flx="relay.connections.add">
								<Trans>Add a community</Trans>
							</Button>
						</div>
					</div>
				</SettingsSection>
				{connection && (
					<SettingsSection
						id="relay-connections-method"
						title={<Trans>How to connect</Trans>}
						description={
							<Trans>
								Used when you join a community with an invitation. Communities you already joined keep the way they
								connect.
							</Trans>
						}
					>
						<div className={styles.stack}>
							{connection.saved_choice_unavailable && (
								<WarningAlert title={<Trans>Your saved connection method is unavailable in this copy of Relay.</Trans>}>
									<Trans>
										Your saved iroh-only choice needs a copy of Relay with iroh. Choose another option here if you want a
										different connection.
									</Trans>
								</WarningAlert>
							)}
							<RadioGroup
								options={connection.modes.map((m) => ({
									value: m.value,
									name: m.label,
									desc: m.explanation,
									disabled: !m.available,
								}))}
								value={connection.mode}
								onChange={(mode) => run('connection.patch', {mode})}
								data-flx="relay.connections.mode"
							/>
							<FieldError error={error} field="mode" />
						</div>
					</SettingsSection>
				)}
				{connection && (
					<SettingsSection id="relay-connections-advanced" title={<Trans>Advanced</Trans>} isAdvanced defaultExpanded={false}>
						<Switch
							label={<Trans>Allow signing in without encryption over the internet</Trans>}
							description={
								<Trans>
									Only for an address that starts with http:// and is not on your home network. Anyone on the way can
									read your password. Automatic never uses such an address unless this is on. If you need it only once,
									Relay asks when you join.
								</Trans>
							}
							value={connection.allow_plain_public_login}
							onChange={(value) => run('connection.patch', {allow_plain_public_login: value})}
						/>
					</SettingsSection>
				)}
				<FieldError error={error} />
			</SettingsTabContent>
		</SettingsTabContainer>
	);
});

export default RelayConnectionsTab;
