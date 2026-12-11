// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Sections of Relay's Encryption tab (inventory rows R1-R9). Status text comes
// from Rust with the egui page's wording; this file only lays it out with
// Fluxer's components. Nothing here holds key material.

import {SettingsSection} from '@app/features/app/components/dialogs/shared/SettingsSection';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {modal} from '@app/features/ui/commands/ModalCommands';
import * as TextCopyCommands from '@app/features/ui/commands/TextCopyCommands';
import {Input} from '@app/features/ui/components/form/FormInput';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {useLingui} from '@lingui/react';
import {Trans} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import {createElement, useState} from 'react';
import {FieldError, Note} from '../../components/RelayControls';
import styles from '../../components/RelaySettings.module.css';
import {RelayHost} from '../../host/RelayHost';
import {TypedConfirmModal} from '../../modals/TypedConfirmModal';
import {RelayScreens} from '../../screens';
import type {E2eeDevice, E2eePerson, Tone} from '../../state/E2eeTypes';
import {groupCode} from '../../state/E2eeTypes';
import RelayE2ee from '../../state/RelayEncryption';

function toneClass(tone: Tone): string | undefined {
	return tone === 'good' ? styles.badgeGood : tone === 'bad' ? styles.fieldError : styles.listRowMeta;
}

/** R1, R2: the summary card at the top and the notices under it. */
export const SummarySection = observer(({onShowOwnCode}: {onShowOwnCode: () => void}) => {
	const status = RelayE2ee.status;
	if (!status?.summary) return null;
	const {summary} = status;
	return (
		<div className={styles.stack} data-flx="relay.e2ee.summary">
			<div className={styles.card}>
				<div className={toneClass(summary.tone)}>{summary.title}</div>
				<Note>{summary.description}</Note>
				{status.problem && <p className={styles.fieldError}>{status.problem}</p>}
				<div className={styles.row}>
					{summary.kind === 'needs_review' && (
						<Button small onClick={RelayE2ee.reviewChanges} data-flx="relay.e2ee.review">
							<Trans>Review changes</Trans>
						</Button>
					)}
					<Button small variant="secondary" onClick={() => void RelayE2ee.call('e2ee.retry')} data-flx="relay.e2ee.refresh">
						<Trans>Refresh devices</Trans>
					</Button>
					{summary.can_show_own_code && (
						<Button small variant="secondary" onClick={onShowOwnCode} data-flx="relay.e2ee.show-own-code">
							<Trans>Show my security code</Trans>
						</Button>
					)}
				</div>
			</div>
			{status.notices?.map((notice) => (
				<div key={notice.device_id} className={styles.card} data-flx="relay.e2ee.notice">
					<div className={styles.cardTitle}>{notice.title}</div>
					<Note>{notice.body}</Note>
					<div className={styles.row}>
						<Button
							small
							variant="secondary"
							onClick={() => void RelayE2ee.call('e2ee.notice.dismiss', {device_id: notice.device_id})}
						>
							<Trans>OK</Trans>
						</Button>
					</div>
				</div>
			))}
			{status.history && fullness(status.history) >= 0.8 && (
				<WarningAlert title={<Trans>History archive nearly full</Trans>}>
					<Trans>
						Your protected history archive is nearly full. Make a history backup before moving to a new device. Relay
						preserves existing messages and keys when the limit is reached.
					</Trans>
				</WarningAlert>
			)}
		</div>
	);
});

function fullness(h: NonNullable<NonNullable<typeof RelayE2ee.status>['history']>): number {
	return Math.max(h.archived_bytes / Math.max(h.byte_limit, 1), h.segments / Math.max(h.segment_limit, 1));
}

/** R9 and R6: the community's message protection, the owner's switch, and this person's open-mode consent. */
export const ProtectionSection = observer(() => {
	const protection = RelayE2ee.protection;
	const [confirmOff, setConfirmOff] = useState(false);
	if (!protection) return null;
	const open = protection.level === 'open';
	const setLevel = (level: 'open' | 'protected') =>
		void RelayE2ee.call('protection.set', {level, revision: protection.revision}).then(() => setConfirmOff(false));
	return (
		<SettingsSection
			id="relay-e2ee-protection"
			title={<Trans>Message protection</Trans>}
			description={<Trans>Whether messages, files and calls in this community use end-to-end encryption.</Trans>}
		>
			<div className={styles.stack}>
				<div className={open ? styles.fieldError : styles.badgeGood}>{protection.title}</div>
				<Note>{protection.description}</Note>
				{open && protection.standing === 'accepted' && (
					<>
						<Note>
							<Trans>You accepted this server without end-to-end encryption.</Trans>
						</Note>
						<div className={styles.row}>
							<Button
								small
								variant="secondary"
								onClick={() => void RelayE2ee.call('e2ee.open_mode.accept', {accepted: false, revision: protection.revision})}
								data-flx="relay.e2ee.keep-encrypted"
							>
								<Trans>Keep my messages encrypted</Trans>
							</Button>
						</div>
						<Note>
							<Trans>
								This keeps your new messages encrypted and ends any current call here. To join again, you must accept the
								server's choice.
							</Trans>
						</Note>
					</>
				)}
				{open && protection.standing === 'needs_decision' && (
					<>
						<Note>
							<Trans>Your messages stay encrypted until you agree.</Trans>
						</Note>
						<div className={styles.row}>
							<Button
								small
								variant="secondary"
								onClick={() => void RelayE2ee.call('e2ee.open_mode.accept', {accepted: true, revision: protection.revision})}
								data-flx="relay.e2ee.accept-open"
							>
								<Trans>Accept and continue</Trans>
							</Button>
						</div>
					</>
				)}
				{protection.owner && !open && !confirmOff && (
					<div className={styles.row}>
						<Button small variant="danger" onClick={() => setConfirmOff(true)} data-flx="relay.e2ee.ask-off">
							<Trans>Turn off end-to-end encryption…</Trans>
						</Button>
					</div>
				)}
				{protection.owner && !open && confirmOff && (
					<WarningAlert title={<Trans>Turn off end-to-end encryption?</Trans>}>
						<div className={styles.stack}>
							<span>
								<Trans>
									This is for the whole community. Nobody is switched automatically. Each person is asked, and until
									they agree their messages stay encrypted.
								</Trans>
							</span>
							<span>
								<Trans>
									Messages, files and calls in this mode can be read by whoever runs the server. Earlier encrypted
									history stays encrypted. You can turn encryption back on at any time.
								</Trans>
							</span>
							<div className={styles.row}>
								<Button small variant="danger" onClick={() => setLevel('open')} data-flx="relay.e2ee.switch-off">
									<Trans>Turn off for this community</Trans>
								</Button>
								<Button small variant="secondary" onClick={() => setConfirmOff(false)}>
									<Trans>Cancel</Trans>
								</Button>
							</div>
						</div>
					</WarningAlert>
				)}
				{protection.owner && open && (
					<div className={styles.row}>
						<Button small variant="secondary" onClick={() => setLevel('protected')} data-flx="relay.e2ee.switch-on">
							<Trans>Turn end-to-end encryption back on</Trans>
						</Button>
					</div>
				)}
				<FieldError error={RelayE2ee.error} field="revision" />
			</div>
		</SettingsSection>
	);
});

const DeviceRow = observer(({person, device}: {person: E2eePerson; device: E2eeDevice}) => {
	const [pasted, setPasted] = useState('');
	const busy = RelayE2ee.isPending(person.user_id, device.device_id);
	const ids = {user_id: person.user_id, device_id: device.device_id};
	return (
		<div className={styles.stack} data-flx="relay.e2ee.device">
			<div className={styles.listRowTitle}>
				<Trans>Device {device.index}</Trans>
			</div>
			<div className={toneClass(device.tone)}>{device.label}</div>
			{device.note && <Note>{device.note}</Note>}
			<div className={styles.mono}>{groupCode(device.security_code)}</div>
			<div className={styles.row}>
				{device.needs_review && (
					<Button
						small
						disabled={busy}
						onClick={() =>
							void RelayE2ee.deviceAction('e2ee.trust.accept', {...ids, fingerprint: device.security_code ?? ''})
						}
						data-flx="relay.e2ee.accept-code"
					>
						<Trans>Accept new code</Trans>
					</Button>
				)}
				<Button
					small
					variant="secondary"
					disabled={busy}
					onClick={() => void RelayScreens.openVerify({userId: person.user_id, deviceId: device.device_id})}
					data-flx="relay.e2ee.compare"
				>
					<Trans>Compare security code</Trans>
				</Button>
				{device.verified && (
					<Button
						small
						variant="secondary"
						disabled={busy}
						onClick={() => void RelayE2ee.deviceAction('e2ee.verify.remove', ids)}
						data-flx="relay.e2ee.unverify"
					>
						<Trans>Remove verified mark</Trans>
					</Button>
				)}
			</div>
			{!device.verified && (
				<details data-flx="relay.e2ee.paste">
					<summary className={styles.listRowMeta}>
						<Trans>Advanced · paste a code or card</Trans>
					</summary>
					<div className={styles.stack}>
						<Note>
							<Trans>Or paste the full code or card they sent you. Do not copy the code from this device list.</Trans>
						</Note>
						<Input
							value={pasted}
							maxLength={4096}
							placeholder="Paste their security code or verification card here"
							onChange={(event) => setPasted(event.target.value)}
						/>
						<div className={styles.row}>
							<Button
								small
								disabled={busy || pasted.trim() === ''}
								onClick={() =>
									void RelayE2ee.deviceAction('e2ee.verify.confirm', {
										...ids,
										fingerprint: device.security_code ?? '',
										pasted,
									}).then((ok) => ok && setPasted(''))
								}
							>
								<Trans>Verify device</Trans>
							</Button>
						</div>
					</div>
				</details>
			)}
			{busy && (
				<Note>
					<Trans>Updating verification…</Trans>
				</Note>
			)}
		</div>
	);
});

/** R2, R3: people and their devices, with verify, accept and remove. */
export const PeopleSection = observer(() => (
	<SettingsSection
		id="relay-e2ee-people"
		title={<Trans>People and devices</Trans>}
		description={
			<Trans>
				Optional: compare security codes with a person to mark them Verified. After that, Relay asks you before
				trusting a new device or code of theirs.
			</Trans>
		}
	>
		<div className={styles.list}>
			{RelayE2ee.people.length === 0 && (
				<Note>
					<Trans>No other devices are registered in this community yet.</Trans>
				</Note>
			)}
			{RelayE2ee.people.map((person) => (
				<div key={person.user_id} className={styles.card} data-flx="relay.e2ee.person">
					<div className={styles.cardHeader}>
						<div className={styles.listRowMain}>
							<span className={styles.listRowTitle}>{person.name}</span>
							<span className={toneClass(person.tone)}>{person.label}</span>
							<span className={styles.listRowMeta}>
								{person.devices.length === 1 ? (
									<Trans>1 registered device</Trans>
								) : (
									<Trans>{person.devices.length} registered devices</Trans>
								)}
							</span>
						</div>
						<Button small variant="secondary" onClick={() => RelayE2ee.toggle(person.user_id)}>
							{person.action}
						</Button>
					</div>
					{RelayE2ee.expanded.has(person.user_id) &&
						person.devices.map((device) => <DeviceRow key={device.device_id} person={person} device={device} />)}
				</div>
			))}
			<FieldError error={RelayE2ee.error} field="pasted" />
		</div>
	</SettingsSection>
));

/** R3: your own security code and verification card. */
export const OwnCodeSection = observer(({open}: {open: boolean}) => {
	const {i18n} = useLingui();
	const own = RelayE2ee.status?.own;
	if (!own) return null;
	return (
		<SettingsSection
			id="relay-e2ee-own-code"
			title={<Trans>Your security code</Trans>}
			isAdvanced
			defaultExpanded={open}
			description={
				<Trans>
					Optional. Compare this code with someone on a call or in person, or send it through a contact method you
					already trust, so they can mark you Verified. It contains public information only.
				</Trans>
			}
		>
			<div className={styles.stack}>
				<div className={styles.mono}>{groupCode(own.security_code)}</div>
				<div className={styles.row}>
					<Button
						small
						variant="secondary"
						disabled={!own.security_code}
						onClick={() => own.security_code && void TextCopyCommands.copy(i18n, own.security_code)}
					>
						<Trans>Copy my security code</Trans>
					</Button>
					<Button
						small
						variant="secondary"
						disabled={!own.card}
						onClick={() => own.card && void TextCopyCommands.copy(i18n, own.card)}
					>
						<Trans>Copy verification card</Trans>
					</Button>
				</div>
				<Note>
					<Trans>
						A new device of yours joins each conversation automatically once the device that manages its keys is online.
					</Trans>
				</Note>
			</div>
		</SettingsSection>
	);
});

/** R4, R5 and the details under "Advanced" on the egui page. */
export const AdvancedSection = observer(() => {
	const status = RelayE2ee.status;
	const devices = RelayE2ee.devices;
	if (!status?.own) return null;
	const history = status.history;
	const revoke = (deviceId: string) =>
		ModalCommands.push(
			modal(() =>
				createElement(TypedConfirmModal, {
					title: 'Revoke your other device?',
					body: "This removes this device's server registration. Conversations must rotate their keys before that device can receive new protected content.",
					expected: deviceId,
					prompt: `Type this exact device ID to confirm: ${deviceId}`,
					confirmLabel: 'Revoke Device',
					run: (typed: string) => RelayHost.call('e2ee.devices.revoke', {device_id: deviceId, typed}),
				}),
			),
		);
	const reset = () =>
		ModalCommands.push(
			modal(() =>
				createElement(TypedConfirmModal, {
					title: 'Reset this device?',
					body: 'This creates a new device and fingerprint. People must verify the new fingerprint before protected conversations and calls can resume. Previous encrypted history may become unreadable on this new device. The server cannot recover its keys.',
					expected: 'RESET DEVICE',
					prompt: 'Type RESET DEVICE to confirm.',
					confirmLabel: 'Reset Device',
					run: (typed: string) => RelayHost.call('e2ee.device.reset', {device_id: status.own?.device_id ?? '', typed}),
				}),
			),
		);
	return (
		<SettingsSection id="relay-e2ee-devices" title={<Trans>Advanced</Trans>} isAdvanced defaultExpanded={false}>
			<div className={styles.stack}>
				{status.problem && <p className={styles.fieldError}>{status.problem}</p>}
				{status.detail && <Note>{status.detail}</Note>}
				<Note>
					<Trans>Current device ID: {status.own.device_id}</Trans>
				</Note>
				{history && (
					<Note>
						{`Protected archive: ${(history.archived_bytes / 1048576).toFixed(1)} MiB of ${(history.byte_limit / 1048576).toFixed(1)} MiB · ${history.records} records · ${history.segments} of ${history.segment_limit} archive segments`}
					</Note>
				)}
				<div className={styles.cardTitle}>
					<Trans>Your registered devices</Trans>
				</div>
				<Note>
					<Trans>Revoke a device you no longer use. This does not approve other people's devices.</Trans>
				</Note>
				<div className={styles.list}>
					{devices?.own.map((device) => (
						<div key={device.device_id} className={styles.listRow}>
							<div className={styles.listRowMain}>
								<span className={styles.listRowTitle}>{device.label}</span>
								<span className={styles.listRowMeta}>Device ID: {device.device_id}</span>
								<span className={styles.mono}>{groupCode(device.security_code)}</span>
							</div>
							{!device.current && (
								<Button small variant="danger" onClick={() => revoke(device.device_id)}>
									<Trans>Revoke this device</Trans>
								</Button>
							)}
						</div>
					))}
				</div>
				<details>
					<summary className={styles.listRowMeta}>
						<Trans>People's device identities</Trans>
					</summary>
					<div className={styles.list}>
						{devices?.identities.map((id) => (
							<div key={`${id.user_id}:${id.device_id}`} className={styles.listRowMain}>
								<span className={styles.listRowMeta}>
									{`${id.name} · Device ${id.index} · Account ID: ${id.user_id} · Device ID: ${id.device_id}`}
								</span>
								<span className={styles.mono}>{groupCode(id.security_code)}</span>
							</div>
						))}
					</div>
				</details>
				<Note>
					<Trans>
						Resetting creates a new device identity. It does not recover old encrypted messages; keep your existing
						device keys.
					</Trans>
				</Note>
				<div className={styles.row}>
					<Button small variant="danger" onClick={reset} data-flx="relay.e2ee.reset">
						<Trans>Reset this encryption device</Trans>
					</Button>
				</div>
				<Note>
					<Trans>
						New people and devices are trusted the first time they are seen. A new device or code of someone you
						verified is only trusted after you accept it. There is no server-side recovery for encryption keys. The
						server can still see account, channel, membership, timing and traffic metadata.
					</Trans>
				</Note>
			</div>
		</SettingsSection>
	);
});
