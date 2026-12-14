// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Entry points other work streams call to open a Relay-only screen, so a
// lock badge, a "verify" button or a first voice join never builds its own
// copy. Agreed hooks:
//   messaging:   openEncryption, openVerify (from send-wait bars and badges)
//   friends/DMs: openVerify (profile card), openEncryption, openGroupInvitations
//   voice:       openSoundSetup (first voice join), openSquads (voice member menu)

import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {modal} from '@app/features/ui/commands/ModalCommands';
import {createElement} from 'react';
import type {AccountIntent} from '../state/AccountEntry';
import type {FlowKind} from '../state/FlowTypes';

export type EncryptionSection = 'people' | 'devices' | 'backup';

async function openUserSettings(initialTab: string, initialSubtab?: string): Promise<void> {
	const {UserSettingsModal} = await import('@app/features/app/components/dialogs/LoadableSettingsModals');
	ModalCommands.push(
		modal(
			() =>
				createElement(UserSettingsModal as never, {
					initialTab,
					initialSubtab,
					'data-flx': 'relay.screens.user-settings-modal',
				}),
			'user-settings',
		),
	);
}

export const RelayScreens = {
	/** The Encryption settings tab, optionally scrolled to one section. */
	openEncryption(options: {section?: EncryptionSection} = {}): Promise<void> {
		return openUserSettings('relay_encryption', options.section ? `relay-e2ee-${options.section}` : undefined);
	},

	/**
	 * Compare security codes with one person. `deviceId` narrows it to one of
	 * their devices; `guildId` picks the community when the person is in several.
	 */
	async openVerify(options: {userId: string; deviceId?: string; guildId?: string}): Promise<void> {
		const {VerifySecurityCodeModal} = await import('../modals/VerifySecurityCodeModal');
		ModalCommands.push(modal(() => createElement(VerifySecurityCodeModal, options)));
	},

	/** "Set up your sound". Resolves when the person finished or skipped it. */
	async openSoundSetup(): Promise<void> {
		const {SoundSetupModal} = await import('../modals/SoundSetupModal');
		await new Promise<void>((resolve) => {
			ModalCommands.push(modal(() => createElement(SoundSetupModal, {onFinished: resolve})));
		});
	},

	/** Squads (named whisper groups). With `userId`, that person's add/remove choices are shown first. */
	async openSquads(options: {userId?: string} = {}): Promise<void> {
		const {SquadsModal} = await import('../modals/SquadsModal');
		ModalCommands.push(modal(() => createElement(SquadsModal, options)));
	},

	/**
	 * A Rust-driven Relay flow: 'join' (invitation or address, also relay://
	 * links), 'invite', 'host_setup', 'handover', 'relay_account', 'password_reset', 'sign_in'.
	 */
	async openFlow(
		kind: FlowKind,
		params?: Record<string, unknown>,
		onDone?: (done: Record<string, unknown>) => void | Promise<boolean>,
	): Promise<void> {
		const {FlowModal} = await import('../modals/FlowModal');
		ModalCommands.push(modal(() => createElement(FlowModal, {kind, params, onDone})));
	},

	/** Only explicit start-screen choices may launch the browser automatically. */
	async openAccount(accountIntent: AccountIntent, onDone: (done: Record<string, unknown>) => void | Promise<boolean>) {
		const {FlowModal} = await import('../modals/FlowModal');
		ModalCommands.push(modal(() => createElement(FlowModal, {kind: 'relay_account', accountIntent, onDone})));
	},

	/** Any user-settings tab by its id (Fluxer's or Relay's). */
	openUserSettings(tab: string, subtab?: string): Promise<void> {
		return openUserSettings(tab, subtab);
	},

	/** Accept or decline invitations to Friends groups (the DM list row opens it). */
	async openGroupInvitations(): Promise<void> {
		const {GroupInvitationsModal} = await import('../modals/GroupInvitationsModal');
		ModalCommands.push(modal(() => createElement(GroupInvitationsModal)));
	},

	/** The Voice & video settings tab. */
	openVoiceSettings(): Promise<void> {
		return openUserSettings('voice_video');
	},
};
