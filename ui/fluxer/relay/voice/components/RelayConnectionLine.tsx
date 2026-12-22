// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The line under the call controls that says how voice travels and how fast,
// for example "Tailscale · direct · 12 ms" (egui connection_path_ui.rs
// connection_path_caption). Words and colour class come from Rust; hover shows
// Rust's explanation. Replaces Fluxer's latency badge in a Relay call
// (relay-patch in voice_connection_status/VoiceConnectionStatusInner.tsx).

import {Tooltip} from '@app/features/ui/tooltip/Tooltip';
import {observer} from 'mobx-react-lite';
import {relayCallState} from '../RelayCallState';
import styles from './RelayConnectionLine.module.css';

export const RelayConnectionLine = observer(() => {
	const line = relayCallState.connection;
	// Without sound the last numbers are old; the panel says it reconnects.
	if (!line || !relayCallState.inCall || relayCallState.sound !== 'up') return null;
	const text = (
		<div
			className={`${styles.line} ${styles[line.quality]}`}
			role="status"
			aria-live="polite"
			data-flx={`relay.call.connection-line.${line.quality}`}
		>
			{line.headline}
		</div>
	);
	if (!line.explanation) return text;
	return (
		<Tooltip text={line.explanation} position="top" maxWidth="xl">
			{text}
		</Tooltip>
	);
});
