// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The line above the window when Relay cannot reach a community, or when its
// sign-in has ended (relay-patch relay_only/015 on GuildsLayout.tsx).

import {Nagbar} from '@app/features/app/components/layout/Nagbar';
import {NagbarButton} from '@app/features/app/components/layout/NagbarButton';
import {NagbarContent} from '@app/features/app/components/layout/NagbarContent';
import {NAGBAR_TONE_NEUTRAL, NAGBAR_TONES} from '@app/features/app/components/layout/NagbarTones';
import {Button} from '@app/features/ui/button/Button';
import type {MessageDescriptor} from '@lingui/core';
import {msg} from '@lingui/core/macro';
import {useLingui} from '@lingui/react/macro';
import {observer} from 'mobx-react-lite';
import type {ReactNode} from 'react';
import {RelayScreens} from '../screens';
import RelayConnection, {type ConnectionProblem} from '../state/RelayConnection';

const AWAY_ONE_DESCRIPTOR = msg({
	message: "Can't reach {name}. Relay keeps trying, and messages you write are sent when it is back.",
	comment: 'Bar above the window while a community or the Friends service cannot be reached.',
});
const AWAY_MANY_DESCRIPTOR = msg({
	message: "Can't reach {names}. Relay keeps trying, and messages you write are sent when they are back.",
	comment: 'Bar above the window while several communities cannot be reached. {names} is a comma-separated list.',
});
const REFUSED_DESCRIPTOR = msg({
	message: "{name} doesn't let Relay in: {reason} Relay keeps trying.",
	comment: 'Bar above the window when a community answers but refuses the connection.',
});
const SIGNED_OUT_DESCRIPTOR = msg({
	message: 'Your sign-in to {name} has ended.',
	comment: 'Bar above the window when a saved sign-in is no longer valid.',
});
const GUEST_ENDED_DESCRIPTOR = msg({
	message: 'Your guest place in {name} has ended. Ask for a new invitation to come back.',
	comment: 'Bar above the window when a guest place is no longer valid.',
});
const NEEDS_SIGN_IN_BODY_DESCRIPTOR = msg({
	message: 'Sign in to see its channels.',
	comment: 'Text in the middle of a community the person is not signed in to.',
});
const GUEST_ENDED_BODY_DESCRIPTOR = msg({
	message: 'Ask for a new invitation to come back.',
	comment: 'Text in the middle of a community where a guest place is no longer valid.',
});
const SIGNED_OUT_OF_DESCRIPTOR = msg({
	message: "You're not signed in to {name}",
	comment: 'Title in the middle of a community the person is not signed in to.',
});
const SIGN_IN_AGAIN_DESCRIPTOR = msg({
	message: 'Sign in again',
	comment: 'Button on the bar above the window when a saved sign-in is no longer valid.',
});

const CONNECTING_DESCRIPTOR = msg({
	message: 'Connecting to {name}',
	comment: 'Title in the middle of a community while Relay connects to it.',
});
const CONNECTING_BODY_DESCRIPTOR = msg({
	message: 'Its channels show here in a moment.',
	comment: 'Text under "Connecting to {name}".',
});
const NOT_CONNECTED_DESCRIPTOR = msg({
	message: "{name} can't be reached",
	comment: 'Title in the middle of a community that cannot be reached and has nothing to show yet.',
});
const NOT_CONNECTED_BODY_DESCRIPTOR = msg({
	message: 'Relay keeps trying. Its channels show here when it is back.',
	comment: 'Text under "{name} can\'t be reached".',
});

interface RelayGuildNotice {
	title: MessageDescriptor;
	body: MessageDescriptor;
	name: string;
	/** Present when a new sign-in opens the community again. */
	action?: ReactNode;
}

/** Title and text for a community that shows no channels because Relay is not connected to it. */
export function relayGuildNotice(guildId: string): RelayGuildNotice | null {
	const problem = RelayConnection.ofGuild(guildId);
	switch (problem?.state) {
		case 'connecting':
			return {title: CONNECTING_DESCRIPTOR, body: CONNECTING_BODY_DESCRIPTOR, name: problem.name};
		case 'away':
		case 'refused':
			return {title: NOT_CONNECTED_DESCRIPTOR, body: NOT_CONNECTED_BODY_DESCRIPTOR, name: problem.name};
		case 'sign_in':
			return {
				title: SIGNED_OUT_OF_DESCRIPTOR,
				body: problem.guest ? GUEST_ENDED_BODY_DESCRIPTOR : NEEDS_SIGN_IN_BODY_DESCRIPTOR,
				name: problem.name,
				action: problem.guest ? undefined : <SignInButton problem={problem} />,
			};
		case 'signed_out':
			return {
				title: SIGNED_OUT_OF_DESCRIPTOR,
				body: problem.guest ? GUEST_ENDED_BODY_DESCRIPTOR : NEEDS_SIGN_IN_BODY_DESCRIPTOR,
				name: problem.name,
				action: problem.guest ? undefined : <SignInButton problem={problem} />,
			};
		default:
			return null;
	}
}

const SIGN_IN_DESCRIPTOR = msg({
	message: 'Sign in',
	comment: 'Button in the middle of a community the person is not signed in to.',
});

const sentence = (text: string) => (/[.!?]$/.test(text) ? text : `${text}.`);

function signIn(problem: ConnectionProblem): void {
	void (problem.friends ? RelayScreens.openFlow('relay_account') : RelayScreens.openFlow('sign_in', {url: problem.url}));
}

function SignInButton({problem}: {problem: ConnectionProblem}) {
	const {i18n} = useLingui();
	return (
		<Button fitContent onClick={() => signIn(problem)} data-flx="relay.guild-notice.sign-in">
			{i18n._(SIGN_IN_DESCRIPTOR)}
		</Button>
	);
}

export const RelayConnectionBar = observer(({isMobile}: {isMobile: boolean}) => {
	const {i18n} = useLingui();
	const {away, signedOut} = RelayConnection;
	const only = away.length === 1 ? away[0] : null;
	const awayText =
		only?.state === 'refused' && only.reason
			? i18n._(REFUSED_DESCRIPTOR, {name: only.name, reason: sentence(only.reason)})
			: only
				? i18n._(AWAY_ONE_DESCRIPTOR, {name: only.name})
				: i18n._(AWAY_MANY_DESCRIPTOR, {names: away.map((problem) => problem.name).join(', ')});
	const alert = NAGBAR_TONES.alert;
	return (
		<>
			{away.length > 0 && (
				<Nagbar
					isMobile={isMobile}
					backgroundColor={NAGBAR_TONE_NEUTRAL.backgroundColor}
					textColor={NAGBAR_TONE_NEUTRAL.textColor}
					dismissible
					onDismiss={() => RelayConnection.close(away)}
					data-flx="relay.connection-bar.away"
				>
					<NagbarContent isMobile={isMobile} message={<span role="status">{awayText}</span>} />
				</Nagbar>
			)}
			{signedOut.map((problem) => (
				<Nagbar
					key={problem.url}
					isMobile={isMobile}
					backgroundColor={alert.backgroundColor}
					textColor={alert.textColor}
					dismissible
					onDismiss={() => RelayConnection.close([problem])}
					data-flx="relay.connection-bar.signed-out"
				>
					<NagbarContent
						isMobile={isMobile}
						message={
							<span role="status">
								{i18n._(problem.guest ? GUEST_ENDED_DESCRIPTOR : SIGNED_OUT_DESCRIPTOR, {name: problem.name})}
							</span>
						}
						actions={
							problem.guest ? undefined : (
								<NagbarButton isMobile={isMobile} onClick={() => signIn(problem)}>
									{i18n._(SIGN_IN_AGAIN_DESCRIPTOR)}
								</NagbarButton>
							)
						}
					/>
				</Nagbar>
			))}
		</>
	);
});
