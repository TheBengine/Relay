// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay's Connections tab (R37, R38): saved self-hosted communities and how
// Relay connects for new invitations. A new tab in the App settings group
// (relay-patch in SettingsConstants.tsx). "Add a community" opens the
// Rust-driven join flow (R39), which also handles relay:// links (R40).

import {SettingsSection} from '@app/features/app/components/dialogs/shared/SettingsSection';
import {SettingsTabContainer, SettingsTabContent} from '@app/features/app/components/dialogs/shared/SettingsTabLayout';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {modal} from '@app/features/ui/commands/ModalCommands';
import {Switch} from '@app/features/ui/components/form/FormSwitch';
import {RadioGroup} from '@app/features/ui/radio_group/RadioGroup';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import type React from 'react';
import {createElement, useCallback, useEffect, useState} from 'react';
import {FieldError, Note} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../host/RelayHost';
import {onPhone} from '../host/RelayPhone';
import {phoneWords} from '../host/RelayPhoneWords';
import type {RelayMethod} from '../host/methods';
import {TypedConfirmModal} from '../modals/TypedConfirmModal';
import {RelayScreens} from '../screens';

interface ConnectionState {
	mode: string;
	modes: Array<{value: string; label: string; explanation: string; available: boolean}>;
	allow_plain_public_login: boolean;
	saved_choice_unavailable: boolean;
}

interface Communities {
	communities: Array<Community>;
}

interface Community {
	url: string;
	server_id: string;
	name: string;
	username: string;
	connected: boolean;
	current: boolean;
	account_free: boolean;
	/** Joined with only a name: no password yet. */
	guest?: boolean;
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

	// Signing out and removing ask first, as the classic window does. The
	// dialog shows Rust's refusal (for example the last signed-in community).
	const confirmLeave = (community: Community, remove: boolean) => {
		const name = community.name || community.url;
		// A guest has no password to come back with: leaving loses the place
		// (crate::guest_join::removal_text and guest_ui's sign-out warning).
		const guestBody = remove
			? 'You joined as a guest. Removing it signs you out, and your place and your messages on this PC are gone. To keep them, choose Keep your place first.'
			: 'You joined as a guest. If you sign out, your place and your messages on this PC are gone. To keep them, choose Keep your place first.';
		ModalCommands.push(
			modal(() =>
				createElement(TypedConfirmModal, {
					title: remove ? phoneWords(`Remove ${name} from this PC?`) : `Sign out of ${name}?`,
					body: phoneWords(community.guest
						? guestBody
						: remove
						? 'This signs you out here and removes the saved connection. Your server, account, messages and encryption keys are kept. You can add the community again later with an invitation.'
						: 'Relay forgets the saved sign-in for this community on this PC. The community stays in your list, and you can sign in again with your password.'),
					expected: null,
					confirmLabel: community.guest
						? remove
							? 'Remove anyway'
							: 'Sign out anyway'
						: remove
						? phoneWords('Remove from this PC')
						: 'Sign out',
					run: () =>
						RelayHost.call(remove ? 'communities.remove' : 'communities.sign_out', {url: community.url}).then(reload),
				}),
			),
		);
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
								<div className={styles.row}>
									{community.guest && (
										<span className={styles.badgeWarn} data-flx="relay.connections.guest">
											<Trans>Guest</Trans>
										</span>
									)}
									{community.guest && community.connected && (
										<Button
											small
											onClick={() =>
												void RelayScreens.openFlow('keep_place', {url: community.url})
											}
											data-flx="relay.connections.keep-place"
										>
											<Trans>Keep your place</Trans>
										</Button>
									)}
									{community.connected ? (
										<span className={styles.badgeGood}>
											<Trans>Connected</Trans>
										</span>
									) : (
										<Button
											small
											variant="secondary"
											onClick={() => void RelayScreens.openFlow('sign_in', {url: community.url})}
										>
											<Trans>Sign in</Trans>
										</Button>
									)}
									{community.connected && !community.current && (
										<Button small variant="secondary" onClick={() => run('communities.switch', {url: community.url})}>
											<Trans>Show its settings</Trans>
										</Button>
									)}
									{community.connected && (
										<Button small variant="secondary" onClick={() => confirmLeave(community, false)}>
											<Trans>Sign out</Trans>
										</Button>
									)}
									<Button small variant="danger" onClick={() => confirmLeave(community, true)}>
										<Trans>Remove</Trans>
									</Button>
								</div>
							</div>
						))}
						<div className={styles.row}>
							<Button small onClick={() => void RelayScreens.openFlow('join')} data-flx="relay.connections.add">
								<Trans>Add a community</Trans>
							</Button>
							{!onPhone && (
								<Button small variant="secondary" onClick={() => void RelayScreens.openFlow('host_setup')} data-flx="relay.connections.host">
									<Trans>Host a server on this PC</Trans>
								</Button>
							)}
						</div>
					</div>
				</SettingsSection>
				{connection && (
					<SettingsSection
						id="relay-connections-method"
						isAdvanced
						defaultExpanded={connection.saved_choice_unavailable}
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
					<SettingsSection id="relay-connections-advanced" title={<Trans>Advanced</Trans>} isAdvanced defaultExpanded={connection.allow_plain_public_login}>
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
