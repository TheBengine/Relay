// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay's screen share picker. Opened instead of Fluxer's picker in a Relay
// call (relay-patch in features/voice/components/modals/ScreenSharePickerModal.tsx
// openScreenSharePickerModal and openScreenShareSourceSwitcherModal).
// Fluxer's own picker reads window.electron and native audio add-ons that do
// not exist here; capture, application sound and layered VP9 run in Rust.
// Built from Fluxer's Modal, SegmentedTabs, PickerGrid and Switch so it looks
// the same.

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {Switch} from '@app/features/ui/components/form/FormSwitch';
import {type SegmentedTab, SegmentedTabs} from '@app/features/ui/segmented_tabs/SegmentedTabs';
import {PickerGrid} from '@app/features/voice/components/modals/screen_share_picker_modal/PickerGrid';
import type {PickerCard} from '@app/features/voice/components/modals/screen_share_picker_modal/shared';
import {msg} from '@lingui/core/macro';
import {useLingui} from '@lingui/react/macro';
import {AppWindowIcon, MonitorIcon} from '@phosphor-icons/react';
import {observer} from 'mobx-react-lite';
import {useCallback, useEffect, useMemo, useState} from 'react';
import {onPhone} from '../../host/RelayPhone';
import {askPhoneForScreen} from '../../screens/phoneScreen';
import {relayCallState} from '../RelayCallState';
import type {RelayHostLike} from '../RelayHostLike';
import {setRelayScreenChoice} from '../RelayMediaPort';
import {
	allowsApplicationAudio,
	type RelayShareLists,
	type RelayShareSource,
	relayShareLists,
	withThumbnails,
} from '../RelayShareSources';

const TITLE_DESCRIPTOR = msg({message: 'Share your screen', comment: 'Relay share picker title.'});
const APPS_DESCRIPTOR = msg({message: 'Applications', comment: 'Relay share picker tab listing windows.'});
const SCREENS_DESCRIPTOR = msg({message: 'Screens', comment: 'Relay share picker tab listing whole screens.'});
const APP_AUDIO_DESCRIPTOR = msg({
	message: 'Share application sound',
	comment: 'Relay share picker switch. Sends the shared window’s own sound; only for windows.',
});
const APP_AUDIO_HINT_DESCRIPTOR = msg({
	message: 'Only the sound of the window you share. Your voice and other apps are not included.',
	comment: 'Relay share picker switch description.',
});
const LAYERED_DESCRIPTOR = msg({
	message: 'Adapt to slow connections',
	comment: 'Relay share picker switch. One layered VP9 stream so slow viewers get a smaller layer.',
});
const HARDWARE_HINT = msg({message: 'Needs Automatic encoding, which you choose in Voice & video.'});
const LAYERED_HINT_DESCRIPTOR = msg({
	message: "Viewers on slow connections get a smaller picture instead of stutter. Uses more of this PC's processor.",
	comment: 'Relay share picker switch description.',
});
const GO_LIVE_DESCRIPTOR = msg({message: 'Go Live', comment: 'Relay share picker button that starts sharing.'});
const SWITCH_DESCRIPTOR = msg({message: 'Switch', comment: 'Relay share picker button that changes the shared source.'});
const SHARE_LABEL_DESCRIPTOR = msg({message: 'Share', comment: 'Relay share picker card action label.'});
const LOAD_FAILED_DESCRIPTOR = msg({
	message: 'Relay could not list your screens and windows.',
	comment: 'Relay share picker error when the source list failed.',
});

type Tab = 'apps' | 'displays';

function toCards(sources: ReadonlyArray<RelayShareSource>, tab: Tab): Array<PickerCard> {
	return sources.map((source) => ({
		id: source.id,
		title: source.name,
		thumbnailSrc: source.thumbnailDataUrl,
		badgeSrc: source.appIconDataUrl,
		placeholderIcon: tab === 'apps' ? AppWindowIcon : MonitorIcon,
	}));
}

interface Props {
	host: RelayHostLike;
	mode: 'start' | 'switch';
}

export const RelaySharePicker = observer(({host, mode}: Props) => {
	const {i18n} = useLingui();
	const [lists, setLists] = useState<RelayShareLists | null>(null);
	const [failed, setFailed] = useState(false);
	const [tab, setTab] = useState<Tab>('apps');
	const [selected, setSelected] = useState<string | null>(null);
	const [applicationAudio, setApplicationAudio] = useState(relayCallState.share.applicationAudio);
	const hardware = relayCallState.hardwareScreen;
	const [layered, setLayered] = useState(relayCallState.share.layered);
	const [starting, setStarting] = useState(false);
	const [shareError, setShareError] = useState<string | null>(null);

	useEffect(() => {
		let live = true;
		// The pictures arrive after the list, as Rust grabs them.
		const stop = host.subscribe('call', (event) => {
			if (live) setLists((current) => (current ? withThumbnails(current, event) : current));
		});
		host
			.call('devices.screens', {thumbnails: true})
			.then((answer) => {
				if (!live) return;
				const next = relayShareLists(answer);
				setLists(next);
				if (next.windows.length === 0 && next.screens.length > 0) setTab('displays');
			})
			.catch(() => live && setFailed(true));
		return () => {
			live = false;
			stop();
		};
	}, [host]);

	const cards = useMemo(
		() => (lists ? toCards(tab === 'apps' ? lists.windows : lists.screens, tab) : []),
		[lists, tab],
	);
	const tabs: Array<SegmentedTab<Tab>> = [
		{id: 'apps', label: i18n._(APPS_DESCRIPTOR)},
		{id: 'displays', label: i18n._(SCREENS_DESCRIPTOR)},
	];
	// Sound comes only with a window; it can be set before a card starts the share.
	const audioAllowed = selected ? allowsApplicationAudio(selected) : tab === 'apps';

	const share = useCallback(
		async (sourceId: string | null) => {
			if (!sourceId || starting) return;
			setStarting(true);
			setShareError(null);
			try {
				const choice = {
					sourceId,
					applicationAudio: allowsApplicationAudio(sourceId) && applicationAudio,
					layered: !hardware && layered,
				};
				setRelayScreenChoice(choice);
				// Switching is a new start in Rust: it replaces the running share.
				await host.call('call.startScreen', choice);
				ModalCommands.pop();
			} catch (error) {
				const message =
					error instanceof Error && error.message
						? error.message
						: 'Relay could not start screen sharing.';
				setShareError(message);
			} finally {
				setStarting(false);
			}
		},
		[starting, applicationAudio, layered, hardware, host],
	);
	// The card's "Share" starts at once, as in Fluxer and Discord; Go Live
	// stays for keyboard use.
	const pick = useCallback(
		(sourceId: string) => {
			setSelected(sourceId);
			void share(sourceId);
		},
		[share],
	);

	return (
		<Modal.Root size="large" centered onClose={ModalCommands.pop} data-flx="relay.share-picker.root">
			<Modal.Header title={i18n._(TITLE_DESCRIPTOR)} data-flx="relay.share-picker.header" />
			<Modal.Content data-flx="relay.share-picker.content">
				<SegmentedTabs
					semantics="tabs"
					ariaLabel={i18n._(TITLE_DESCRIPTOR)}
					tabs={tabs}
					selectedTab={tab}
					onTabChange={(next: Tab) => {
						setTab(next);
						setSelected(null);
					}}
					data-flx="relay.share-picker.tabs"
				/>
				{/* Above the pictures, because a click on one starts the share. */}
				<Switch
					label={i18n._(APP_AUDIO_DESCRIPTOR)}
					description={i18n._(APP_AUDIO_HINT_DESCRIPTOR)}
					value={audioAllowed && applicationAudio}
					disabled={!audioAllowed}
					onChange={setApplicationAudio}
					data-flx="relay.share-picker.application-audio"
				/>
				{failed ? (
					<p role="alert" data-flx="relay.share-picker.error">
						{i18n._(LOAD_FAILED_DESCRIPTOR)}
					</p>
				) : (
					<PickerGrid
						cards={cards}
						activeTab={tab}
						activeShareLabel={i18n._(SHARE_LABEL_DESCRIPTOR)}
						pendingSelectionId={starting ? selected : null}
						selectedCardId={selected}
						devicePreviewsEnabled={false}
						onSelect={pick}
						onPreviewImageError={() => undefined}
						data-flx="relay.share-picker.grid"
					/>
				)}
				<Switch
					label={i18n._(LAYERED_DESCRIPTOR)}
					description={i18n._(hardware ? HARDWARE_HINT : LAYERED_HINT_DESCRIPTOR)}
					disabled={hardware}
					value={!hardware && layered}
					onChange={setLayered}
					data-flx="relay.share-picker.layered"
				/>
				{shareError && (
					<p role="alert" data-flx="relay.share-picker.share-error">
						{shareError}
					</p>
				)}
			</Modal.Content>
			<Modal.Footer data-flx="relay.share-picker.footer">
				<Button
					disabled={!selected}
					submitting={starting}
					onClick={() => void share(selected)}
					data-flx="relay.share-picker.go-live"
				>
					{i18n._(mode === 'switch' ? SWITCH_DESCRIPTOR : GO_LIVE_DESCRIPTOR)}
				</Button>
			</Modal.Footer>
		</Modal.Root>
	);
});

/** For the relay-patch in openScreenSharePickerModal / openScreenShareSourceSwitcherModal. */
export function openRelaySharePicker(host: RelayHostLike, mode: 'start' | 'switch' = 'start'): void {
	if (onPhone) {
		askPhoneForScreen();
		return;
	}
	ModalCommands.push(ModalCommands.modal(() => <RelaySharePicker host={host} mode={mode} />));
}
