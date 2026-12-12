// SPDX-License-Identifier: AGPL-3.0-or-later
//
// "Continue with my Relay account" above Fluxer's sign-in form (relay-patch
// 010 on LoginPage.tsx, R54). The Rust flow 'relay_account' signs in to the
// Relay account in the browser and then to a community with it; the core
// then holds that session. The page finishes the usual way: it logs in as
// `name@address` with RELAY_SESSION, which the people area answers from the
// session the core already holds and never sends to a server.

import type {RuntimeConfigSnapshot} from '@app/features/app/state/InstanceSnapshotStore';
import {Routes} from '@app/app/Routes';
import * as AuthenticationCommands from '@app/features/auth/commands/AuthenticationCommands';
import {loginWithPassword} from '@app/features/auth/state/AuthFlow';
import {Button} from '@app/features/ui/button/Button';
import {msg} from '@lingui/core/macro';
import {Trans, useLingui} from '@lingui/react/macro';
import {useEffect, useState} from 'react';
import {RelayHost} from '../host/RelayHost';
import type {PanelView} from '../state/FlowTypes';
import {RelayScreens} from './index';

const OPEN_FAILED = msg({
	message: 'Relay signed in, but this window could not open the community. Sign in below.',
	comment: 'Shown under the Relay account button when the community login could not be finished in the page.',
});

/** Agreed with the people area: only the core's open session answers it. */
export const RELAY_SESSION = '\u0001relay-session';

export function RelayAccountStart({
	runtimeSnapshot,
	onLoginComplete,
}: {
	runtimeSnapshot: RuntimeConfigSnapshot | null;
	onLoginComplete?: () => void;
}) {
	const {i18n} = useLingui();
	const [error, setError] = useState<string | null>(null);
	// Shown only when this copy of Relay has an account service: the Account
	// panel lists the "relay-account" section then.
	const [available, setAvailable] = useState(false);
	useEffect(() => {
		if (!RelayHost.connected) return;
		let live = true;
		RelayHost.call<PanelView>('panel.get', {panel: 'account', guild_id: null})
			.then((view) => live && setAvailable(view.sections.some((section) => section.id === 'relay-account' && section.fields.length > 0)))
			.catch(() => undefined);
		return () => {
			live = false;
		};
	}, []);
	if (!RelayHost.connected || !available) return null;
	const finish = async (done: Record<string, unknown>) => {
		const login = typeof done.login === 'string' ? done.login : null;
		if (!login || !runtimeSnapshot) return;
		try {
			const result = await loginWithPassword({login, password: RELAY_SESSION, runtimeSnapshot});
			if (result.type !== 'success') {
				setError(i18n._(OPEN_FAILED));
				return;
			}
			await AuthenticationCommands.completeLogin({...result.payload, runtimeSnapshot}, {redirectPath: Routes.ME});
			onLoginComplete?.();
		} catch {
			setError(i18n._(OPEN_FAILED));
		}
	};
	return (
		<div style={{display: 'flex', flexDirection: 'column', gap: 8, marginBottom: 16}}>
			<Button
				variant="primary"
				onClick={() => void RelayScreens.openFlow('relay_account', {}, (done) => void finish(done))}
				data-flx="relay.account-start.continue"
			>
				<Trans>Continue with my Relay account</Trans>
			</Button>
			{error && <p style={{color: 'var(--status-danger)', margin: 0}}>{error}</p>}
		</div>
	);
}
