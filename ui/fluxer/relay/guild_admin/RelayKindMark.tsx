// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Whether a Relay community is end-to-end encrypted or open, shown where a
// member decides what to write or whom to invite: before the community name in
// its header, at the top of its settings, and in the invite window. The bridge
// marks each guild with RELAY_ENCRYPTED or RELAY_OPEN (`guild_admin::caps`).
// Same words as Relay's own protection page.

import Guilds from '@app/features/guild/state/Guilds';
import {Tooltip} from '@app/features/ui/tooltip/Tooltip';
import {LockSimpleIcon, LockSimpleOpenIcon} from '@phosphor-icons/react';
import {observer} from 'mobx-react-lite';
import type React from 'react';
import {RELAY_FEATURE_ENCRYPTED, RELAY_FEATURE_OPEN} from './RelayGuildAdmin';

export type RelayKind = 'encrypted' | 'open';

export function relayKind(guildId: string | null | undefined): RelayKind | null {
	if (!guildId) return null;
	const features = Guilds.getGuild(guildId)?.features;
	if (!features) return null;
	if (features.has(RELAY_FEATURE_ENCRYPTED)) return 'encrypted';
	if (features.has(RELAY_FEATURE_OPEN)) return 'open';
	return null;
}

export const RELAY_KIND_TEXT: Record<RelayKind, {label: string; about: string}> = {
	encrypted: {
		label: 'End-to-end encrypted',
		about: 'Messages, files and calls are encrypted on each device. The person who runs the server cannot read them.',
	},
	open: {
		label: 'Not end-to-end encrypted',
		about:
			'The person who runs the server can read all messages and files and can listen to calls. The connection to the server is still encrypted in transit.',
	},
};

const COLOR: Record<RelayKind, string> = {
	encrypted: 'var(--status-online, #23a55a)',
	open: 'var(--status-danger, #f23f43)',
};

function KindIcon({kind, size}: {kind: RelayKind; size: number}) {
	const Icon = kind === 'encrypted' ? LockSimpleIcon : LockSimpleOpenIcon;
	return <Icon size={size} weight="bold" aria-hidden />;
}

/** A small lock before the community name; the tooltip says what it means. */
export const RelayKindMark = observer(function RelayKindMark({
	guildId,
	size = 16,
}: {
	guildId: string;
	size?: number;
}) {
	const kind = relayKind(guildId);
	if (!kind) return null;
	const text = RELAY_KIND_TEXT[kind];
	return (
		<Tooltip text={`${text.label}. ${text.about}`} position="bottom" maxWidth="xl">
			<span
				role="img"
				aria-label={text.label}
				data-flx={`relay.guild-admin.kind-mark.${kind}`}
				style={{display: 'inline-flex', flex: 'none', alignItems: 'center', marginRight: 6, color: COLOR[kind]}}
			>
				<KindIcon kind={kind} size={size} />
			</span>
		</Tooltip>
	);
});

/** The same in words, for settings and the invite window. */
export const RelayKindNotice = observer(function RelayKindNotice({
	guildId,
	extra,
	style,
}: {
	guildId: string;
	/** A sentence after the explanation, for the place it is shown in. */
	extra?: string;
	style?: React.CSSProperties;
}) {
	const kind = relayKind(guildId);
	if (!kind) return null;
	const text = RELAY_KIND_TEXT[kind];
	return (
		<div
			data-flx={`relay.guild-admin.kind-notice.${kind}`}
			style={{
				display: 'flex',
				gap: 10,
				alignItems: 'flex-start',
				padding: '10px 12px',
				borderRadius: 8,
				border: `1px solid ${COLOR[kind]}`,
				background: 'var(--background-secondary, transparent)',
				...style,
			}}
		>
			<span style={{color: COLOR[kind], display: 'inline-flex', paddingTop: 2}}>
				<KindIcon kind={kind} size={18} />
			</span>
			<div style={{display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0}}>
				<strong style={{color: 'var(--text-primary)'}}>{text.label}</strong>
				<span style={{color: 'var(--text-secondary)', fontSize: '0.875rem', lineHeight: 1.4}}>
					{text.about}
					{extra ? ` ${extra}` : ''}
				</span>
			</div>
		</div>
	);
});
