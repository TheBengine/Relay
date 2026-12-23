// SPDX-License-Identifier: AGPL-3.0-or-later
import * as ToastCommands from '@app/features/ui/commands/ToastCommands';
import {copy} from '@app/features/ui/commands/TextCopyCommands';
import {Toasts} from '@app/features/ui/toast/Toasts';
import {useToastAnchor} from '@app/features/ui/toast/ToastAnchor';
import {setActivePortalHost, PortalHostContext} from '@app/features/ui/overlay/PortalHostContext';
import {i18n} from '@lingui/core';
import {useRef, useState} from 'react';
import {log, scene} from '../scene';

const B = ({id, run}: {id: string; run: () => void}) => <button type="button" id={id} onClick={run}>{id}</button>;
const LONG = 'A long sentence that has to be cut into several lines, as it says much more than what fits beside the edges of the window, and goes on a little more until the third line is reached.';

scene('toasts/kinds', () => (
	<>
		<B id="success" run={() => ToastCommands.success('Saved')} />
		<B id="error" run={() => ToastCommands.error('Failed to save')} />
		<B id="info" run={() => ToastCommands.createToast({type: 'info', children: 'For your information', timeout: 9000})} />
		<B id="long" run={() => ToastCommands.createToast({type: 'error', children: LONG, timeout: 9000})} />
		<B id="rich" run={() => ToastCommands.createToast({type: 'success', children: <><b>Bold</b> and <i>slanted</i></>, timeout: 9000})} />
		<B id="copy" run={() => void copy(i18n, 'text')} />
		<B id="copy-quietly" run={() => void copy(i18n, 'text', true)} />
		<Toasts />
	</>
));
scene('toasts/callbacks', () => {
	const last = useRef('');
	const show = (more: object) => () => { last.current = ToastCommands.createToast({type: 'info', children: 'Told', timeout: 60000, onClose: () => log('close'), ...more}); };
	return (
		<>
			<B id="plain" run={show({})} />
			<B id="click" run={show({onClick: () => log('click')})} />
			<B id="timeout" run={show({timeout: 0, onTimeout: () => log('timeout')})} />
			<B id="short" run={show({timeout: 10})} />
			<B id="default" run={show({timeout: undefined})} />
			<B id="destroy" run={() => ToastCommands.destroyToast(last.current)} />
			<B id="destroy-other" run={() => ToastCommands.destroyToast('another')} />
			<Toasts />
		</>
	);
});
const Anchor = ({height}: {height: number}) => {
	const ref = useRef<HTMLDivElement>(null);
	useToastAnchor(ref);
	return <div ref={ref} style={{height, background: 'navy'}} />;
};
scene('toasts/anchor', () => {
	const [heights, setHeights] = useState([50.5, 0]);
	return (
		<>
			{heights.map((h, i) => <Anchor key={i} height={h} />)}
			<B id="show" run={() => ToastCommands.createToast({type: 'info', children: 'Below', timeout: 60000})} />
			<B id="more" run={() => setHeights([50.5, 0, 90])} />
			<B id="none" run={() => setHeights([])} />
			<Toasts />
		</>
	);
});
scene('toasts/host', () => {
	const [host, setHost] = useState<HTMLElement | null>(null);
	const [shown, setShown] = useState(true);
	return (
		<>
			<div id="host" ref={setHost} />
			<B id="show" run={() => { setActivePortalHost(null); ToastCommands.createToast({type: 'info', children: 'Here', timeout: 60000}); }} />
			<B id="toggle" run={() => setShown((s) => !s)} />
			{shown && host && <PortalHostContext.Provider value={host}><Toasts /></PortalHostContext.Provider>}
			{shown && <Toasts ownerDocument={document} />}
		</>
	);
});
