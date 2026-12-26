// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Relay's start and sign-in screen (relay-patch 010 on LoginPage.tsx).
//
// Guest home is local until an invitation or an explicit account flow succeeds.

import type {RuntimeConfigSnapshot} from '@app/features/app/state/InstanceSnapshotStore';
import {Routes} from '@app/app/Routes';
import * as AuthenticationCommands from '@app/features/auth/commands/AuthenticationCommands';
import loginStyles from '@app/features/auth/components/pages/LoginPage.module.css';
import {useAuthPresentation} from '@app/features/auth/flow/useAuthPresentation';
import {loginWithPassword} from '@app/features/auth/state/AuthFlow';
import {AuthCardVariant, AuthLayoutContentMode} from '@app/features/auth/state/AuthLayoutContext';
import {Button} from '@app/features/ui/button/Button';
import Modal from '@app/features/ui/state/Modal';
import {msg} from '@lingui/core/macro';
import {Trans, useLingui} from '@lingui/react/macro';
import {useCallback, useEffect, useRef, useState} from 'react';
import {createPortal} from 'react-dom';
import {setStartLoginCompleter} from '../RelayStartup';
import {RelayHost} from '../host/RelayHost';
import {onPhone, onPhoneBack} from '../host/RelayPhone';
import type {PanelView} from '../state/FlowTypes';
import styles from './RelayAccountStart.module.css';
import {when} from 'mobx';
import {observer} from 'mobx-react-lite';
import RelayConnection from '../state/RelayConnection';
import {RelayScreens} from './index';

const OPEN_FAILED = msg({
	message: 'Relay signed in, but this window could not open the community. Try signing in again below.',
	comment: 'Shown on the start screen when finishing the session in the page failed.',
});

/** Agreed with the people area: only the core's open session answers it. */
export const RELAY_SESSION = '\u0001relay-session';

interface SavedCommunity {
	url: string;
	name: string;
	guest?: boolean;
}

interface CommunitiesResponse {
	communities: Array<SavedCommunity>;
	/** A login that is open in Relay's core, to sign the page in with. */
	resume?: string | null;
}

export const RelayAccountStart = observer(function RelayAccountStart({
	runtimeSnapshot,
	onLoginComplete,
}: {
	runtimeSnapshot: RuntimeConfigSnapshot | null;
	onLoginComplete?: () => void;
}) {
	const {i18n} = useLingui();
	useAuthPresentation({contentMode: AuthLayoutContentMode.CARD, variant: AuthCardVariant.STANDARD});

	const [error, setError] = useState<string | null>(null);
	const [account, setAccount] = useState<'unknown' | 'unavailable' | 'available' | 'connected'>('unknown');
	const [guest, setGuest] = useState(false);
	const [communities, setCommunities] = useState<Array<SavedCommunity>>([]);
	const [resume, setResume] = useState<string | null>(null);

	const reloadStartData = useCallback(() => {
		if (!RelayHost.connected) return;
		RelayHost.call<PanelView>('panel.get', {panel: 'account', guild_id: null})
			.then((view) => {
				const section = view.sections.find((item) => item.id === 'relay-account');
				if (!section || (!section.fields.length && !section.actions.length)) setAccount('unavailable');
				else setAccount(section.actions.some((action) => action.id === 'sign_out') ? 'connected' : 'available');
			})
			.catch(() => setAccount('unavailable'));
		RelayHost.call<CommunitiesResponse>('communities.list')
			.then((result) => {
				setCommunities((result.communities ?? []).filter((item) => !item.guest));
				setResume(result.resume ?? null);
			})
			.catch(() => undefined);
	}, []);

	useEffect(() => {
		reloadStartData();
		const stop = RelayHost.subscribe('connection', reloadStartData);
		return stop;
	}, [reloadStartData]);

	/** The login this page is signing in with, or has. */
	const resumed = useRef<string | null>(null);
	const finish = useCallback(
		async (done: Record<string, unknown>) => {
			const login = typeof done.login === 'string' ? done.login : null;
			if (!login || !runtimeSnapshot) {
				reloadStartData();
				return false;
			}
			setError(null);
			resumed.current = login;
			try {
				const result = await loginWithPassword({login, password: RELAY_SESSION, runtimeSnapshot});
				if (result.type !== 'success') {
					setError(i18n._(OPEN_FAILED));
					return false;
				}
				await AuthenticationCommands.completeLogin({...result.payload, runtimeSnapshot}, {redirectPath: Routes.ME});
				onLoginComplete?.();
				return true;
			} catch {
				setError(i18n._(OPEN_FAILED));
				return false;
			}
		},
		[i18n, onLoginComplete, reloadStartData, runtimeSnapshot],
	);

	// Relay is still signed in to a server, only this page is not: carry on
	// without asking. Relay says nothing after the person logged out.
	// A dialog opened here can be signed in before its last step: a new server
	// still has to be shared. Entering then would start the dialog over, so
	// this waits until it has finished or was closed.
	const [inDialog, setInDialog] = useState(false);
	const dialog = (opened: Promise<void>) => {
		setInDialog(true);
		void opened.finally(() => when(() => !Modal.hasModalOpen(), () => setInDialog(false)));
	};
	useEffect(() => {
		if (inDialog || !resume || !runtimeSnapshot || resumed.current === resume) return;
		void finish({login: resume});
	}, [finish, inDialog, resume, runtimeSnapshot]);

	useEffect(() => {
		setStartLoginCompleter(finish);
		return () => setStartLoginCompleter(null);
	}, [finish]);

	useEffect(() => {
		if (!guest) return undefined;
		return onPhoneBack(() => {
			if (Modal.hasModalOpen()) return false;
			setGuest(false);
			return true;
		});
	}, [guest]);

	if (!RelayHost.connected) return null;

	const changeGuestMode = (enabled: boolean) => {
		setError(null);
		setGuest(enabled);
	};
	const open = (kind: 'join' | 'host_setup' | 'sign_in') =>
		dialog(RelayScreens.openFlow(kind, {}, finish));
	const accountReady = account === 'available' || account === 'connected';
	const accountButtons = accountReady && (
		<>
			<Button type="button" variant="primary" fitContainer
				onClick={() => dialog(RelayScreens.openAccount('sign_in', finish))} data-flx="relay.account-start.continue">
				{account === 'connected' ? <Trans>Open Relay</Trans> : <Trans>Sign in to Relay</Trans>}
			</Button>
			{account === 'available' && (
				<button type="button" className={styles.link} onClick={() => dialog(RelayScreens.openAccount('register', finish))}
					data-flx="relay.start.register">
					<Trans>Create a Relay account</Trans>
				</button>
			)}
		</>
	);
	// Servers this person already has a login on come first: after a sign-in
	// has ended there is nothing to join again.
	const ended = RelayConnection.problems.filter((problem) => problem.state === 'sign_in');
	const savedLogins = (
		<>
			{ended.map((problem) => (
				<p key={problem.url} className={styles.error} role="status" data-flx="relay.start.ended">
					{problem.guest ? (
						<Trans>Your guest place in {problem.name} has ended. Ask for a new invitation to come back.</Trans>
					) : (
						<Trans>Your sign-in to {problem.name} has ended.</Trans>
					)}
				</p>
			))}
			{communities.slice(0, 3).map((item) => (
				<Button key={item.url} type="button" variant={accountReady ? 'secondary' : 'primary'} fitContainer
					onClick={() => dialog(RelayScreens.openFlow('sign_in', {url: item.url}, finish))}
					data-flx="relay.start.saved-server">
					<Trans>Sign in to {item.name || item.url}</Trans>
				</Button>
			))}
		</>
	);
	const alert = error && <p className={styles.error} role="alert" data-flx="relay.start.error">{error}</p>;
	const join = (
		<Button type="button" variant="primary" fitContainer onClick={() => open('join')} data-flx="relay.start.join">
			<Trans>Join with an invitation</Trans>
		</Button>
	);
	const host = !onPhone && (
		<Button type="button" variant="secondary" fitContainer onClick={() => open('host_setup')} data-flx="relay.start.host">
			<Trans>Host a server on this PC</Trans>
		</Button>
	);

	if (guest) {
		return createPortal(
			<div className={styles.home} data-flx="relay.guest.home">
				<nav className={styles.rail} aria-label={i18n._(msg`Servers`)}>
					<span className={styles.mark} aria-hidden="true">R</span>
					<button type="button" className={styles.plus} aria-label={i18n._(msg`Join with an invitation`)}
						title={i18n._(msg`Join with an invitation`)} onClick={() => open('join')} data-flx="relay.guest.plus">
						<span aria-hidden="true">+</span>
					</button>
				</nav>
				<div className={styles.workspace}>
					<header className={styles.bar}>
						<strong><Trans>Guest</Trans></strong>
						<button type="button" className={styles.link} onClick={() => changeGuestMode(false)}>
							<Trans>Back to sign in</Trans>
						</button>
					</header>
					<div className={styles.empty}>
						<h1><Trans>Welcome to Relay</Trans></h1>
						<p className={styles.railHint}><Trans>Use the + button to join a server whenever you have an invitation.</Trans></p>
						{join}
						{host}
						<details className={styles.more}>
							<summary><Trans>Saved servers and other options</Trans></summary>
							<div className={styles.actions}>
								{communities.map((item) => (
									<Button key={item.url} type="button" variant="secondary" fitContainer
										onClick={() => dialog(RelayScreens.openFlow('sign_in', {url: item.url}, finish))}>
										{item.name || item.url}
									</Button>
								))}
								<Button type="button" variant="secondary" fitContainer onClick={() => open('sign_in')}
									data-flx="relay.start.sign-in">
									<Trans>Sign in to a server</Trans>
								</Button>
							</div>
						</details>
						{alert}
						{accountReady && <div className={styles.account}>{accountButtons}</div>}
					</div>
				</div>
			</div>,
			document.body,
		);
	}

	return (
		<div className={loginStyles.form} data-flx="relay.start-screen">
			<h1 className={loginStyles.title}><Trans>Welcome to Relay</Trans></h1>
			<div className={styles.actions}>
				{accountButtons}
				{savedLogins}
				<Button type="button" variant={accountReady || communities.length > 0 ? 'secondary' : 'primary'} fitContainer
					onClick={() => changeGuestMode(true)} data-flx="relay.start.guest">
					<Trans>Continue as guest</Trans>
				</Button>
				<button type="button" className={styles.link} onClick={() => open('join')} data-flx="relay.start.invite">
					<Trans>I have an invitation</Trans>
				</button>
			</div>
			{alert}
		</div>
	);
});
