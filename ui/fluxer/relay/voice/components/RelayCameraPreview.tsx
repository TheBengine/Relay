// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Shown instead of Fluxer's camera preview in the Relay shell (relay-patch in
// features/voice/components/modals/CameraPreviewModal.tsx). Fluxer's preview
// opens the camera in the page with getUserMedia; WebView2 gives the page no
// camera, so it always ended in "Failed to start camera preview". In Relay,
// Rust opens the camera chosen in Relay's settings, and the own camera shows
// as a tile in the call once it is on.

import * as Modal from '@app/features/app/components/dialogs/Modal';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import MediaEngine from '@app/features/voice/engine/MediaEngineFacade';
import {msg} from '@lingui/core/macro';
import {useLingui} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import {useState} from 'react';
import {relayCallState} from '../RelayCallState';

const TITLE_DESCRIPTOR = msg({message: 'Camera', comment: 'Relay camera dialog title.'});
const ON_HINT_DESCRIPTOR = msg({
	message: 'Your camera is on. You see yourself as a tile in the call.',
	comment: 'Relay camera dialog text while the camera is on.',
});
const OFF_HINT_DESCRIPTOR = msg({
	message: 'Relay opens the camera chosen in Voice & video settings. Once it is on, you see yourself as a tile in the call.',
	comment: 'Relay camera dialog text while the camera is off.',
});
const TURN_ON_DESCRIPTOR = msg({message: 'Turn on camera', comment: 'Relay camera dialog button.'});
const TURN_OFF_DESCRIPTOR = msg({message: 'Turn off camera', comment: 'Relay camera dialog button.'});
const CLOSE_DESCRIPTOR = msg({message: 'Close', comment: 'Relay camera dialog button.'});

export interface RelayCameraPreviewProps {
	/** Fluxer's own "turn on" action from the caller, when it gave one. */
	onEnableCamera?: () => void | Promise<void>;
}

export const RelayCameraPreview = observer(function RelayCameraPreview({onEnableCamera}: RelayCameraPreviewProps) {
	const {i18n} = useLingui();
	const [busy, setBusy] = useState(false);
	const on = relayCallState.camera;

	const toggle = async () => {
		if (busy) return;
		setBusy(true);
		try {
			if (on) {
				await MediaEngine.setCameraEnabled(false);
			} else if (onEnableCamera) {
				await onEnableCamera();
			} else {
				await MediaEngine.setCameraEnabled(true);
			}
			ModalCommands.pop();
		} finally {
			setBusy(false);
		}
	};

	return (
		<Modal.Root size="small" centered onClose={ModalCommands.pop} data-flx="relay.camera-preview.root">
			<Modal.Header title={i18n._(TITLE_DESCRIPTOR)} data-flx="relay.camera-preview.header" />
			<Modal.Content data-flx="relay.camera-preview.content">
				<p data-flx="relay.camera-preview.hint">{i18n._(on ? ON_HINT_DESCRIPTOR : OFF_HINT_DESCRIPTOR)}</p>
			</Modal.Content>
			<Modal.Footer data-flx="relay.camera-preview.footer">
				<Button variant="secondary" onClick={ModalCommands.pop} data-flx="relay.camera-preview.close">
					{i18n._(CLOSE_DESCRIPTOR)}
				</Button>
				<Button submitting={busy} onClick={() => void toggle()} data-flx="relay.camera-preview.toggle">
					{i18n._(on ? TURN_OFF_DESCRIPTOR : TURN_ON_DESCRIPTOR)}
				</Button>
			</Modal.Footer>
		</Modal.Root>
	);
});
