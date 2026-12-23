// SPDX-License-Identifier: AGPL-3.0-or-later
import * as Modal from '@app/features/app/components/dialogs/Modal';
import {ModalStack} from '@app/features/app/components/dialogs/ModalStack';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {modal} from '@app/features/ui/commands/ModalCommands';
import {Button} from '@app/features/ui/button/Button';
import LayerManager from '@app/features/ui/state/LayerManager';
import {Toasts} from '@app/features/ui/toast/Toasts';
import {startLiveResizeTracking} from '@app/features/window/state/LiveResize';
import {CrownIcon} from '@phosphor-icons/react';
import {type ReactNode, useEffect, useRef, useState} from 'react';
import {log, scene} from '../scene';

LayerManager.init();
let setLiveResizing = (_active: boolean) => {};
(window as any).electron = {onWindowLiveResizeChange: (told: typeof setLiveResizing) => { setLiveResizing = told; }};
startLiveResizeTracking();
delete (window as any).electron;

const B = ({id, run}: {id: string; run?: () => void}) => <button type="button" id={id} onClick={run ?? (() => log(id))}>{id}</button>;
/** Buttons on the page and the windows they open. */
export const Page = ({all, children}: {all: Record<string, () => void>; children?: ReactNode}) => {
	useEffect(() => () => ModalCommands.popAll(), []);
	return (
		<>
			{Object.entries(all).map(([id, run]) => <B key={id} id={id} run={run} />)}
			{children}
			<ModalStack />
		</>
	);
};
const lines = (count: number) => Array.from({length: count}, (_, i) => <p key={i}>Line {i + 1}</p>);
const usual = (more: object = {}, count = 3, title: ReactNode = 'A window', what: ReactNode = 'What it is about.') => modal(() => (
	<Modal.Root data-flx="gallery.root" {...more}>
		<Modal.Header title={title} />
		<Modal.Content>
			<Modal.ContentLayout>
				<Modal.Description>{what}</Modal.Description>
				<Modal.InputGroup><input id="first" /><input id="second" /></Modal.InputGroup>
				{lines(count)}
			</Modal.ContentLayout>
		</Modal.Content>
		<Modal.Footer>
			<Button variant="secondary" onClick={() => ModalCommands.pop()}>Cancel</Button>
			<Button onClick={() => log('done')} id="done">Done</Button>
		</Modal.Footer>
	</Modal.Root>
));
const open = (more?: object, count?: number) => () => ModalCommands.push(usual(more, count));

scene('dialogs/sizes', () => (
	<Page all={{small: open({size: 'small', centered: true}), medium: open(), large: open({size: 'large'}), xlarge: open({size: 'xlarge'}), fullscreen: open({size: 'fullscreen'}), own: open({className: 'mine', id: 'own-id', style: {maxWidth: 300}})}} />
));
scene('dialogs/closing', () => (
	<Page all={{plain: open(), told: open({onClose: () => log('close')}), animated: open({onAnimationComplete: () => log('complete')}), forgetful: open({disableHistoryManagement: true})}} />
));
scene('dialogs/back', () => <Page all={{plain: open(), told: open({onClose: () => log('close')})}} />);
scene('dialogs/keyboard', () => (
	<Page all={{plain: open(), none: () => ModalCommands.push(modal(() => <Modal.Root><Modal.Header title="Nothing here" hideCloseButton /><Modal.Content><p>Text</p></Modal.Content></Modal.Root>))}} />
));
scene('dialogs/scrolling', () => <Page all={{long: open({transitionPreset: 'instant'}, 60), small: open({size: 'small', transitionPreset: 'instant'}, 60), fullscreen: open({size: 'fullscreen', transitionPreset: 'instant'}, 60)}} />);
scene('dialogs/presets', () => (
	<Page
		all={{
			instant: open({transitionPreset: 'instant'}),
			quick: open({transitionPreset: 'quick', backdropTone: 'strong'}),
			slide: open({transitionPreset: 'profile-slide'}),
			slot: open({backdropSlot: <div id="slot" style={{position: 'absolute', inset: 0, background: 'linear-gradient(navy, teal)'}} />}),
		}}
	/>
));
const Initial = () => {
	const second = useRef<HTMLInputElement>(null);
	return (
		<Modal.Root initialFocusRef={second}>
			<Modal.ScreenReaderLabel text="Only heard" />
			<Modal.InsetCloseButton onClick={() => log('inset')} />
			<Modal.Content padding="none" className="content"><input id="a" /><input id="b" ref={second} /></Modal.Content>
			<Modal.FormFooter stretchButtons className="foot"><Button>One</Button><Button>Two</Button></Modal.FormFooter>
		</Modal.Root>
	);
};
const Parts = () => (
	<Modal.Root size="small">
		<Modal.Header title={<b>Dark</b>} variant="dark" icon={<CrownIcon size={20} />} id="heading" onClose={() => log('header close')} data-flx="mine">
			<div id="below">Below the title</div>
		</Modal.Header>
		<Modal.ScreenReaderLabel text="And heard" id="heard" />
		<Modal.Content><Modal.ContentLayout className="x" data-flx="layout"><Modal.Description className="y">Text</Modal.Description><Modal.InputGroup className="z">In</Modal.InputGroup></Modal.ContentLayout></Modal.Content>
		<Modal.Footer stretchButtons className="foot"><Button>One</Button><Button>Two</Button></Modal.Footer>
	</Modal.Root>
);
scene('dialogs/parts', () => <Page all={{initial: () => ModalCommands.push(modal(() => <Initial />)), parts: () => ModalCommands.push(modal(() => <Parts />)), label: () => ModalCommands.push(modal(() => <Modal.Root><Modal.ScreenReaderLabel text="x" /><Modal.InsetCloseButton ariaLabel="Away" className="own" disabled /></Modal.Root>))}} />);

const Nested = ({level}: {level: number}) => (
	<Modal.Root size={level % 2 ? 'medium' : 'small'}>
		<Modal.Header title={`Level ${level}`} />
		<Modal.Content><B id={`more-${level}`} run={() => ModalCommands.push(modal(() => <Nested level={level + 1} />))} /></Modal.Content>
		<Modal.Footer><Button id={`all-${level}`} onClick={() => ModalCommands.popAll()}>Close all</Button></Modal.Footer>
	</Modal.Root>
);
scene('dialogs/stacked', () => <Page all={{open: () => ModalCommands.push(modal(() => <Nested level={1} />))}} />);
scene('dialogs/background', () => {
	const settings = (type: any, title: string) => () => ModalCommands.push(Object.assign(usual({size: 'fullscreen'}, 1, title, <><B id={`over-${type}`} run={open({size: 'small'})} /><B id={`again-${type}`} run={() => settings(type, 'Another')()} /><B id={`channel-${type}`} run={() => settings('channel-settings', 'Channel')()} /></>), {modalType: type}));
	return <Page all={{user: settings('user-settings', 'User'), pop: () => ModalCommands.popByModalType('user-settings')}} />;
});
const Counted = ({name}: {name: string}) => {
	const [count, setCount] = useState(0);
	return <Modal.Root><Modal.Header title={`${name} ${count}`} /><Modal.Content><B id="count" run={() => setCount((c) => c + 1)} /><B id="b-other" run={() => ModalCommands.push(modal(() => <Other />))} /><B id="b-keyed" run={() => ModalCommands.pushWithKey(modal(() => <Counted name="new" />), 'mine')} /><B id="b-update" run={() => ModalCommands.update('mine', () => modal(() => <Counted name="updated" />))} /><B id="b-by-type" run={() => ModalCommands.popByType(Counted)} /><B id="b-all-by-type" run={() => ModalCommands.popAllByType(Counted)} /><B id="b-key" run={() => ModalCommands.popWithKey('mine')} /><B id="b-top" run={() => log(ModalCommands.getTopModalKey() === 'mine')} /></Modal.Content></Modal.Root>;
};
const Other = () => <Modal.Root><Modal.Header title="Other" /><Modal.Content><B id="o-counted" run={() => ModalCommands.push(modal(() => <Counted name="again" />))} /><B id="o-by-type" run={() => ModalCommands.popByType(Counted)} /><B id="o-all-by-type" run={() => ModalCommands.popAllByType(Counted)} /><B id="o-key" run={() => ModalCommands.popWithKey('mine')} /><B id="o-top" run={() => log(ModalCommands.getTopModalKey() === 'mine')} /></Modal.Content></Modal.Root>;
scene('dialogs/commands', () => <Page all={{keyed: () => ModalCommands.pushWithKey(modal(() => <Counted name="first" />), 'mine')}} />);
scene('dialogs/fun', () => <Page all={{open: () => ModalCommands.push(modal(() => <Counted name="again" />))}}><Toasts /></Page>);
scene('dialogs/alone', () => {
	const [shown, setShown] = useState(false);
	return (
		<>
			<B id="show" run={() => setShown(true)} />
			{shown && <Modal.Root onClose={() => { log('close'); setShown(false); }}><Modal.Header title="By itself" /><Modal.Content><input id="in" /></Modal.Content></Modal.Root>}
		</>
	);
});
scene('dialogs/resizing', () => {
	useEffect(() => () => setLiveResizing(false), []);
	return <Page all={{open: () => ModalCommands.push(modal(() => <Modal.Root size="small"><Modal.Header title="Pinned" /><Modal.Content><B id="start" run={() => setLiveResizing(true)} /><B id="stop" run={() => setLiveResizing(false)} /></Modal.Content></Modal.Root>))}} />;
});
