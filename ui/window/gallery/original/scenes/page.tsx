// SPDX-License-Identifier: AGPL-3.0-or-later
import {
	AccountTooNewBarrier, DefaultBarrier, NotMemberLongEnoughBarrier, SendMessageDisabledBarrier, TimeoutBarrier,
} from '@app/features/channel/components/barriers/BarrierComponents';
import Updater from '@app/features/app/state/Updater';
import {ChannelHeader} from '@app/features/channel/components/ChannelHeader';
import {RouterProvider} from '@app/features/platform/components/router/RouterReact';
import {type ReactNode, useLayoutEffect, useRef, useState} from 'react';
import {scene} from '../scene';

/** The window's build puts `flx-i18n` around `<Trans>`; the gallery's does not. */
const Translated = ({children}: {children: ReactNode}) => {
	const ref = useRef<HTMLDivElement>(null);
	useLayoutEffect(() => {
		for (const message of ref.current!.querySelectorAll('[data-flx$=".barrier-base.message"]')) {
			const around = document.createElement('flx-i18n');
			around.setAttribute('data-flx', 'i18n.translation-safe-message.wrap-text-segments.flx-i18n');
			around.append(...message.childNodes); message.append(around);
		}
	}, []);
	return <div ref={ref}>{children}</div>;
};

scene('page/barriers', () => (
	<Translated>
		<DefaultBarrier />
		<SendMessageDisabledBarrier />
	</Translated>
));
scene('page/barriers-timed', () => (
	<Translated>
		<AccountTooNewBarrier initialTimeRemaining={0} />
		<NotMemberLongEnoughBarrier initialTimeRemaining={3725000} />
		<TimeoutBarrier initialTimeRemaining={65000} />
	</Translated>
));
// Relay updates itself: its header never offers a newer page.
Object.defineProperty(Updater, 'updateInfo', {configurable: true, value: {web: {available: false}, native: {available: false}}});
/** The header asks for the address. */
const state = {location: new URL(location.href), matches: []};
const router: any = {getState: () => state, subscribe: () => () => {}, destroy: () => {}, canHandle: () => false};
const Routed = ({children}: {children: ReactNode}) => <RouterProvider router={router}>{children}</RouterProvider>;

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
