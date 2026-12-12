// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay's own rows in the voice member menu (egui voice_view.rs member
// context menu): Priority speaker, Whisper to this person, Shout to this room,
// and the squad entry. Shown under Fluxer's volume slider by the relay-patch
// in features/ui/action_menu/VoiceParticipantContextMenu.tsx, only for other
// people and only while in a Relay call.

import {CheckboxItem, MenuItem} from '@app/features/ui/action_menu/ContextMenu';
import {MenuGroup} from '@app/features/ui/action_menu/MenuGroup';
import {msg} from '@lingui/core/macro';
import {useLingui} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import {useCallback} from 'react';
import {RelayScreens} from '../../screens';
import {relayCallState} from '../RelayCallState';
import {roomPeers} from '../RelayShareSources';

const PRIORITY_DESCRIPTOR = msg({
	message: 'Priority speaker',
	comment: 'Relay voice member menu checkbox. Keeps this person loud while other voices are lowered.',
});
const WHISPER_DESCRIPTOR = msg({
	message: 'Whisper to this person - hold {key}',
	comment: 'Relay voice member menu item. {key} is the whisper hold key, for example F8.',
});
const SHOUT_DESCRIPTOR = msg({
	message: 'Shout to this room - hold {key}',
	comment: 'Relay voice member menu item. Whisper to everyone else in this voice room while the key is held.',
});
const STOP_WHISPER_DESCRIPTOR = msg({
	message: 'Stop whispering',
	comment: 'Relay voice member menu item. Clears the whisper target.',
});
const SQUADS_DESCRIPTOR = msg({
	message: 'Squads…',
	comment: 'Relay voice member menu item. Opens squads (saved whisper groups) to add or remove this person.',
});

interface Props {
	userId: string;
	currentUserId: string | null;
	/** Everyone in this voice room (Fluxer user ids), for "Shout to this room". */
	roomUserIds: ReadonlyArray<string>;
	onClose: () => void;
}

export const RelayVoiceMemberMenuItems = observer(({userId, currentUserId, roomUserIds, onClose}: Props) => {
	const {i18n} = useLingui();
	const state = relayCallState;
	const {whisper} = state;
	const togglePriority = useCallback((on: boolean) => void state.setPriority(userId, on), [state, userId]);
	if (!state.inCall || userId === currentUserId) return null;
	const whisperingHere = state.isWhisperTarget(userId);
	return (
		<MenuGroup data-flx="relay.voice-member-menu.group">
			<CheckboxItem
				checked={state.isPriority(userId)}
				onCheckedChange={togglePriority}
				data-flx="relay.voice-member-menu.priority"
			>
				{i18n._(PRIORITY_DESCRIPTOR)}
			</CheckboxItem>
			{whisper.enabled && (
				<MenuItem
					onClick={() => {
						void state.whisperTo(userId);
						onClose();
					}}
					data-flx="relay.voice-member-menu.whisper"
				>
					{i18n._(WHISPER_DESCRIPTOR, {key: whisper.key || 'F8'})}
				</MenuItem>
			)}
			{whisper.enabled && (
				<MenuItem
					onClick={() => {
						void state.shoutToRoom(roomPeers(roomUserIds, currentUserId));
						onClose();
					}}
					data-flx="relay.voice-member-menu.shout"
				>
					{i18n._(SHOUT_DESCRIPTOR, {key: whisper.key || 'F8'})}
				</MenuItem>
			)}
			{whisper.enabled && whisperingHere && (
				<MenuItem
					onClick={() => {
						void state.stopWhisper();
						onClose();
					}}
					data-flx="relay.voice-member-menu.stop-whisper"
				>
					{i18n._(STOP_WHISPER_DESCRIPTOR)}
				</MenuItem>
			)}
			<MenuItem
				onClick={() => {
					onClose();
					void RelayScreens.openSquads({userId});
				}}
				data-flx="relay.voice-member-menu.squads"
			>
				{i18n._(SQUADS_DESCRIPTOR)}
			</MenuItem>
		</MenuGroup>
	);
});
