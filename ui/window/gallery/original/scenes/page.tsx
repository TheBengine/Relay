// SPDX-License-Identifier: AGPL-3.0-or-later
import {
	AccountTooNewBarrier, DefaultBarrier, NotMemberLongEnoughBarrier, SendMessageDisabledBarrier, TimeoutBarrier,
} from '@app/features/channel/components/barriers/BarrierComponents';
import Updater from '@app/features/app/state/Updater';
import {ChannelHeader} from '@app/features/channel/components/ChannelHeader';
import {RouterProvider} from '@app/features/platform/components/router/RouterReact';
import {type ReactNode, useState} from 'react';
import {scene} from '../scene';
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
