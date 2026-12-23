// SPDX-License-Identifier: AGPL-3.0-or-later
import {
	AccountTooNewBarrier, DefaultBarrier, NotMemberLongEnoughBarrier, SendMessageDisabledBarrier, TimeoutBarrier,
} from '@app/features/channel/components/barriers/BarrierComponents';
import RuntimeConfig from '@app/features/app/state/RuntimeConfig';
import Updater from '@app/features/app/state/Updater';
import {MatureContentChannelGate} from '@app/features/channel/components/MatureContentChannelGate';
import {ChannelAccessGateModal} from '@app/features/channel/components/modals/ChannelAccessGateModal';
import {MatureContentGateReason} from '@app/features/guild/state/GuildMatureContentAgree';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {modal} from '@app/features/ui/commands/ModalCommands';
import {ChannelHeader} from '@app/features/channel/components/ChannelHeader';
import {RouterProvider} from '@app/features/platform/components/router/RouterReact';
import {type ReactNode, useState} from 'react';
import {scene} from '../scene';
import {Page} from './dialogs';
import {useMarkdownStores} from './markdown';

scene('page/barriers', () => (
	<div>
		<DefaultBarrier />
		<SendMessageDisabledBarrier />
	</div>
));
scene('page/barriers-timed', () => (
	<div>
		<AccountTooNewBarrier initialTimeRemaining={0} />
		<NotMemberLongEnoughBarrier initialTimeRemaining={3725000} />
		<TimeoutBarrier initialTimeRemaining={65000} />
	</div>
));
const {MATURE_CONTENT_CHECK_REQUIRED: closed, CONSENT_REQUIRED: consent} = MatureContentGateReason;
/** Relay is a server of one's own: without help pages. */
const Gates = () => {
	Object.defineProperty(RuntimeConfig, 'isSelfHosted', {configurable: true, value: () => true});
	return (
	<div>
		{[closed, consent].flatMap((reason) => (['guild', 'category', 'channel'] as const).map((scope) => (
			<MatureContentChannelGate key={reason + scope} reason={reason} scope={scope} />
		)))}
	</div>
);
};
scene('page/gates', () => <Gates />);
const gate = (reason: MatureContentGateReason, key: string) => () =>
	ModalCommands.pushWithKey(modal(() => <ChannelAccessGateModal reason={reason} />), key);
scene('page/gate-windows', () => <Page all={{consent: gate(consent, 'a'), closed: gate(closed, 'b')}} />);
// Relay updates itself: its header never offers a newer page.
Object.defineProperty(Updater, 'updateInfo', {configurable: true, value: {web: {available: false}, native: {available: false}}});
/** The header asks for the address. */
const state = {location: new URL(location.href), matches: []};
export const router: any = {getState: () => state, subscribe: () => () => {}, destroy: () => {}, canHandle: () => false};
const Routed = ({children}: {children: ReactNode}) => {
	useMarkdownStores();
	return <RouterProvider router={router}>{children}</RouterProvider>;
};

scene('page/header', () => {
	const [wide, setWide] = useState(true);
	return (
		<Routed>
			<div style={{width: wide ? 800 : 320}}>
				<ChannelHeader leftContent={<b>Friends</b>} showMembersToggle={false} showPins={false} />
			</div>
			<button type="button" id="width" onClick={() => setWide((w) => !w)}>width</button>
		</Routed>
	);
});
scene('page/header-members', () => <Routed><ChannelHeader leftContent={<b>Friends</b>} showMembersToggle showPins={false} /></Routed>);
