// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay's start and sign-in screen (relay-patch 010 on LoginPage.tsx).
//
// Shows four clear choices in order so a non-technical person never needs to
// know about `name@host`, URL schemes, or paths:
//   1. Join with an invitation
//   2. Sign in to a server
//   3. Continue with my Relay account (when configured)
//   4. Host a server on this PC
//
// When this PC already knows one or more communities, a "Sign in again" form
// is shown below for those saved servers, using Username + Password (never
// "Email") and Relay's own password-reset flow.

import type {RuntimeConfigSnapshot} from '@app/features/app/state/InstanceSnapshotStore';
import {Routes} from '@app/app/Routes';
import * as AuthenticationCommands from '@app/features/auth/commands/AuthenticationCommands';
import loginStyles from '@app/features/auth/components/pages/LoginPage.module.css';
import {useAuthPresentation} from '@app/features/auth/flow/useAuthPresentation';
import {getAuthErrorMessage} from '@app/features/auth/hooks/useAuthForm';
import {loginWithMfaCode, loginWithPassword} from '@app/features/auth/state/AuthFlow';
import {AuthCardVariant, AuthLayoutContentMode} from '@app/features/auth/state/AuthLayoutContext';
import {Button} from '@app/features/ui/button/Button';
import {Input} from '@app/features/ui/components/form/FormInput';
import {msg} from '@lingui/core/macro';
import {Trans, useLingui} from '@lingui/react/macro';
import {type FormEvent, useCallback, useEffect, useState} from 'react';
import {setStartLoginCompleter} from '../RelayStartup';
import {RelayHost} from '../host/RelayHost';
import type {PanelView} from '../state/FlowTypes';
import {RelayScreens} from './index';
import {isPlace, openPlace} from './openPlace';

const OPEN_FAILED = msg({
	message: 'Relay signed in, but this window could not open the community. Try signing in again below.',
	comment: 'Shown on the start screen when finishing the session in the page failed.',
});

const SIGN_IN_FAILED = msg({
	message: 'Could not sign in. Check your username and password and try again.',
	comment: 'Fallback error on the start screen saved-server sign-in form.',
});

/** Agreed with the people area: only the core's open session answers it. */
export const RELAY_SESSION = '\u0001relay-session';

interface SavedCommunity {
	url: string;
	server_id: string;
	name: string;
	username: string;
	connected: boolean;
	guest?: boolean;
}

interface CommunitiesResponse {
	communities: Array<SavedCommunity>;
}

export function RelayAccountStart({
	runtimeSnapshot,
	onLoginComplete,
}: {
	runtimeSnapshot: RuntimeConfigSnapshot | null;
	onLoginComplete?: () => void;
}) {
	const {i18n} = useLingui();
	useAuthPresentation({contentMode: AuthLayoutContentMode.CARD, variant: AuthCardVariant.STANDARD});

	const [error, setError] = useState<string | null>(null);
	const [accountAvailable, setAccountAvailable] = useState(false);
	const [communities, setCommunities] = useState<Array<SavedCommunity>>([]);
	const [selectedUrl, setSelectedUrl] = useState<string>('');
	const [username, setUsername] = useState('');
	const [password, setPassword] = useState('');
	const [mfaTicket, setMfaTicket] = useState<string | null>(null);
	const [mfaCode, setMfaCode] = useState('');
	const [submitting, setSubmitting] = useState(false);

	const reloadStartData = useCallback(() => {
		if (!RelayHost.connected) return;
		RelayHost.call<PanelView>('panel.get', {panel: 'account', guild_id: null})
			.then((view) => {
				setAccountAvailable(
					view.sections.some(
						(section) => section.id === 'relay-account' && (section.fields.length > 0 || section.actions.length > 0),
					),
				);
			})
			.catch(() => undefined);
		RelayHost.call<CommunitiesResponse>('communities.list')
			.then((result) => {
				const list = result.communities ?? [];
				setCommunities(list);
				if (list.length > 0) {
					setSelectedUrl((current) => {
						const match = list.find((item) => item.url === current) ?? list[0];
						setUsername((prev) => (prev || !match ? prev : match.username));
						return match.url;
					});
				}
			})
			.catch(() => undefined);
	}, []);

	useEffect(() => {
		reloadStartData();
		const stop = RelayHost.subscribe('connection', reloadStartData);
		return stop;
	}, [reloadStartData]);

	const finish = useCallback(
		async (done: Record<string, unknown>) => {
			const login = typeof done.login === 'string' ? done.login : null;
			if (!login || !runtimeSnapshot) {
				reloadStartData();
				return;
			}
			setError(null);
			try {
				const result = await loginWithPassword({login, password: RELAY_SESSION, runtimeSnapshot});
				if (result.type !== 'success') {
					setError(i18n._(OPEN_FAILED));
					return;
				}
				await AuthenticationCommands.completeLogin({...result.payload, runtimeSnapshot}, {redirectPath: Routes.ME});
				onLoginComplete?.();
				if (isPlace(done.open)) openPlace(done.open);
			} catch {
				setError(i18n._(OPEN_FAILED));
			}
		},
		[i18n, onLoginComplete, reloadStartData, runtimeSnapshot],
	);

	useEffect(() => {
		setStartLoginCompleter(finish);
		return () => setStartLoginCompleter(null);
	}, [finish]);

	if (!RelayHost.connected) return null;

	const selected = communities.find((item) => item.url === selectedUrl) ?? communities[0] ?? null;

	const selectCommunity = (community: SavedCommunity) => {
		setSelectedUrl(community.url);
		setUsername(community.username);
		setPassword('');
		setMfaTicket(null);
		setMfaCode('');
		setError(null);
	};

	const handleSavedSignIn = async (event: FormEvent) => {
		event.preventDefault();
		if (!selected || !runtimeSnapshot || submitting) return;
		setError(null);
		setSubmitting(true);
		try {
			if (mfaTicket !== null) {
				const code = mfaCode.trim();
				if (!code) {
					setError('Enter the code from your authenticator app.');
					return;
				}
				const payload = await loginWithMfaCode({code, ticket: mfaTicket, runtimeSnapshot});
				await AuthenticationCommands.completeLogin({...payload, runtimeSnapshot}, {redirectPath: Routes.ME});
				onLoginComplete?.();
				return;
			}
			const trimmed = username.trim();
			if (!trimmed || !password) {
				setError('Enter your username and password.');
				return;
			}
			// Relay servers refuse a password under 10 bytes before checking it
			// (relay-server validate_auth); say so here, without a round trip.
			if (new TextEncoder().encode(password).length < 10) {
				setError('Relay passwords are at least 10 characters. Check the password for this server.');
				return;
			}
			const login = `${trimmed}@${selected.url}`;
			const result = await loginWithPassword({login, password, runtimeSnapshot});
			if (result.type === 'mfa') {
				setMfaTicket(result.challenge.ticket);
				setMfaCode('');
				return;
			}
			if (result.type !== 'success') {
				setError(i18n._(SIGN_IN_FAILED));
				return;
			}
			await AuthenticationCommands.completeLogin({...result.payload, runtimeSnapshot}, {redirectPath: Routes.ME});
			onLoginComplete?.();
		} catch (err) {
			setError(getAuthErrorMessage(err, i18n) || i18n._(SIGN_IN_FAILED));
		} finally {
			setSubmitting(false);
		}
	};

	return (
		<div className={loginStyles.form} data-flx="relay.start-screen">
			<div style={{textAlign: 'center'}}>
				<h1 className={loginStyles.title} style={{marginBottom: 4}}>
					{communities.length > 0 ? <Trans>Sign in to Relay</Trans> : <Trans>Welcome to Relay</Trans>}
				</h1>
				<p style={{color: 'var(--text-secondary)', fontSize: '0.875rem', margin: 0}}>
					<Trans>Your friends. Your server.</Trans>
				</p>
			</div>

			<div style={{display: 'flex', flexDirection: 'column', gap: 10}}>
				<Button
					type="button"
					variant="primary"
					fitContainer
					onClick={() => void RelayScreens.openFlow('join', {}, (done) => void finish(done))}
					data-flx="relay.start.join"
				>
					<Trans>Join with an invitation</Trans>
				</Button>

				<Button
					type="button"
					variant="secondary"
					fitContainer
					onClick={() => void RelayScreens.openFlow('sign_in', {}, (done) => void finish(done))}
					data-flx="relay.start.sign-in"
				>
					<Trans>Sign in to a server</Trans>
				</Button>

				{accountAvailable && (
					<Button
						type="button"
						variant="secondary"
						fitContainer
						onClick={() => void RelayScreens.openFlow('relay_account', {}, (done) => void finish(done))}
						data-flx="relay.account-start.continue"
					>
						<Trans>Sign in or create a Relay account</Trans>
					</Button>
				)}

				<Button
					type="button"
					variant="secondary"
					fitContainer
					onClick={() => void RelayScreens.openFlow('host_setup', {}, (done) => void finish(done))}
					data-flx="relay.start.host"
				>
					<Trans>Host a server on this PC</Trans>
				</Button>
			</div>

			{error && (
				<p style={{color: 'var(--status-danger)', fontSize: '0.875rem', margin: 0}} role="alert" data-flx="relay.start.error">
					{error}
				</p>
			)}

			{selected && (
				<form
					onSubmit={(event) => void handleSavedSignIn(event)}
					style={{
						display: 'flex',
						flexDirection: 'column',
						gap: 12,
						paddingTop: 14,
						borderTop: '1px solid var(--background-modifier-accent)',
					}}
					data-flx="relay.start.sign-in-again"
				>
					<div style={{display: 'flex', flexDirection: 'column', gap: 4}}>
						<span style={{fontWeight: 600, fontSize: '0.95rem', color: 'var(--text-primary)'}}>
							<Trans>Sign in again</Trans>
						</span>
						<span style={{fontSize: '0.8125rem', color: 'var(--text-secondary)'}}>
							{selected.name || selected.url}
						</span>
					</div>

					{communities.length > 1 && (
						<div style={{display: 'flex', flexWrap: 'wrap', gap: 6}}>
							{communities.map((community) => (
								<Button
									key={community.url}
									type="button"
									small
									variant={community.url === selected.url ? 'primary' : 'secondary'}
									onClick={() => selectCommunity(community)}
								>
									{community.name || community.url}
								</Button>
							))}
						</div>
					)}

					<Input
						type="text"
						label="Username"
						value={username}
						autoComplete="username"
						spellCheck={false}
						disabled={submitting}
						onChange={(event) => {
							setUsername(event.target.value);
							setError(null);
						}}
						data-flx="relay.start.saved-username"
					/>

					<Input
						type="password"
						label="Password"
						value={password}
						autoComplete="current-password"
						disabled={submitting}
						onChange={(event) => {
							setPassword(event.target.value);
							setError(null);
						}}
						data-flx="relay.start.saved-password"
					/>

					{mfaTicket !== null && (
						<Input
							type="text"
							label="Authenticator code"
							placeholder="123456"
							value={mfaCode}
							autoComplete="one-time-code"
							disabled={submitting}
							onChange={(event) => setMfaCode(event.target.value)}
							data-flx="relay.start.saved-mfa"
						/>
					)}

					<Button
						type="submit"
						variant="primary"
						fitContainer
						submitting={submitting}
						disabled={submitting || !runtimeSnapshot}
						data-flx="relay.start.saved-submit"
					>
						<Trans>Sign in</Trans>
					</Button>

					<div style={{display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8}}>
						<button
							type="button"
							className={loginStyles.link}
							style={{background: 'none', border: 'none', padding: 0}}
							onClick={() =>
								void RelayScreens.openFlow('password_reset', {url: selected.url}, (done) => void finish(done))
							}
							data-flx="relay.start.forgot"
						>
							<Trans>Forgot your password?</Trans>
						</button>
						<button
							type="button"
							className={loginStyles.link}
							style={{background: 'none', border: 'none', padding: 0}}
							onClick={() => void RelayScreens.openFlow('sign_in', {url: selected.url}, (done) => void finish(done))}
							data-flx="relay.start.more-options"
						>
							<Trans>Use passkey or Relay account</Trans>
						</button>
					</div>
				</form>
			)}
		</div>
	);
}
