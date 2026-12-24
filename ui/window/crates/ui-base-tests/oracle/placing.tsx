// The present window's own components, shown as src/placing/pages.rs shows the new ones.
import {Popout} from '@app/features/ui/popover/PopoverPopout';
import {Popouts} from '@app/features/ui/popover/PopoverPopouts';
import {usePopoutResizePositionController} from '@app/features/ui/popover/PopoutResizePositionContext';
import {usePopout} from '@app/features/ui/hooks/usePopout';
import LayerManager from '@app/features/ui/state/LayerManager';
import PopoutState from '@app/features/ui/state/Popout';
import * as PopoutCommands from '@app/features/ui/commands/PopoutCommands';
import {menu} from '@app/features/ui/state/ContextMenu';
import KeyboardMode from '@app/features/ui/state/KeyboardMode';
import {HoverFloatingTooltipSurface} from '@app/features/ui/tooltip/HoverFloatingTooltipSurface';
import {HoverFloatingTooltipTrigger} from '@app/features/ui/tooltip/HoverFloatingTooltipTrigger';
import {Tooltip} from '@app/features/ui/tooltip/Tooltip';
import {useHoverFloatingTooltip} from '@app/features/ui/tooltip/useHoverFloatingTooltip';
import {autoUpdate, FloatingFocusManager, FloatingOverlay, FloatingPortal, flip, offset, shift, useClick, useDismiss, useFloating, useInteractions, useRole} from '@floating-ui/react';
import {observer} from 'mobx-react-lite';
import {useRef, useState} from 'react';
import {flushSync} from 'react-dom';
import {createRoot, type Root} from 'react-dom/client';

let root: Root | undefined;
let lines: Array<string> = [];
const log = (line: string) => void lines.push(line);
export const take_log = () => lines.splice(0).join(' ');
export const show = (name: keyof typeof pages, into: Element) => {
	const Page = pages[name];
	root = createRoot(into);
	flushSync(() => root!.render(<Page />));
};
export const clear = () => {
	root?.unmount();
	KeyboardMode.keyboardModeEnabled = false;
	menu.open = false;
};
export const set_keyboard_mode = (on: boolean) => void (KeyboardMode.keyboardModeEnabled = on);
export const set_menu_open = (on: boolean) => void (menu.open = on);

const at = (left: number, top: number) => ({position: 'absolute', left, top, width: 60, height: 30}) as const;
const Plain = ({name}: {name: string}) => <b>{name}</b>;

function Tooltips() {
	const [text, setText] = useState('Short');
	const [disabled, setDisabled] = useState(false);
	return (
		<div style={{height: 300, overflow: 'auto'}} id="scroller">
			<div style={{height: 900}}>
				<Tooltip text={text}>
					<button type="button" id="a" style={at(300, 100)} aria-describedby="other" onClick={() => log('click')} onMouseEnter={() => log('enter')} onFocus={() => log('focus')} disabled={disabled}>
						A
					</button>
				</Tooltip>
				<Tooltip text="Beside" position="right" delay={250} size="large" type="error" maxWidth="xl">
					<button type="button" id="b" style={at(400, 100)}>
						<i aria-hidden="true">x</i>
					</button>
				</Tooltip>
				<Tooltip text={() => <em>made</em>} position="bottom" nudge={4} padding={2} maxWidth="none" ariaHidden>
					<b id="c" style={at(200, 100)}>C</b>
				</Tooltip>
				<Tooltip text="Not for every component">
					<Plain name="wrapped" />
				</Tooltip>
				<Tooltip text="At the edge, where it finds no room above">
					<a id="d" href="#d" style={at(0, 0)}>
						D
					</a>
				</Tooltip>
				<Tooltip text="  ">
					<button type="button" id="e" style={at(500, 100)}>
						E
					</button>
				</Tooltip>
				<button type="button" id="longer" onClick={() => setText('A much longer text than before')} />
				<button type="button" id="disable" onClick={() => setDisabled((is) => !is)} />
			</div>
		</div>
	);
}

function Hovers() {
	const tooltip = useHoverFloatingTooltip(200, 'right');
	return (
		<div style={{height: 300}}>
			<HoverFloatingTooltipTrigger tooltip={tooltip}>
				<button type="button" id="a" style={at(300, 100)}>
					A
				</button>
			</HoverFloatingTooltipTrigger>
			<HoverFloatingTooltipSurface tooltip={tooltip} className="mine" portalDataFlx="p" presenceDataFlx="q" data-flx="a.b">
				<div id="inside" style={{width: 80, height: 90}} />
			</HoverFloatingTooltipSurface>
			<p>{tooltip.state.isOpen ? 'open' : 'closed'}</p>
		</div>
	);
}

function Dialog({id, inert, empty, returns = true}: {id: string; inert?: boolean; empty?: boolean; returns?: boolean}) {
	const [open, setOpen] = useState(false);
	const {refs, floatingStyles, context} = useFloating({
		open,
		onOpenChange: (next, _event, reason) => (log(`${id} ${next} ${reason}`), setOpen(next)),
		placement: 'bottom-start',
		middleware: [offset(4), flip(), shift({padding: 8})],
		whileElementsMounted: autoUpdate,
	});
	const {getReferenceProps, getFloatingProps} = useInteractions([useClick(context), useDismiss(context), useRole(context, {role: 'dialog'})]);
	const second = useRef<HTMLButtonElement>(null);
	return (
		<>
			<button type="button" id={id} ref={refs.setReference} {...getReferenceProps()}>
				{id}
			</button>
			{open && (
				<FloatingPortal>
					<FloatingOverlay lockScroll={inert} className="over" style={{zIndex: 3}}>
						<FloatingFocusManager
							context={context}
							visuallyHiddenDismiss={inert}
							outsideElementsInert={inert}
							returnFocus={returns}
							initialFocus={inert ? second : 0}
							getInsideElements={() => [document.querySelector('#kept')!]}
						>
							<div ref={refs.setFloating} id={`${id}-content`} style={floatingStyles} {...getFloatingProps()}>
								{!empty && (
									<>
										<input id={`${id}-1`} />
										<button type="button" id={`${id}-2`} ref={second} onClick={() => setOpen(false)} />
										<button type="button" disabled />
										<input type="radio" name="r" id={`${id}-3`} defaultChecked />
										<input type="radio" name="r" />
										<Dialog id={`${id}-in`} />
									</>
								)}
							</div>
						</FloatingFocusManager>
					</FloatingOverlay>
				</FloatingPortal>
			)}
		</>
	);
}

const Dialogs = () => (
	<div style={{height: 1500}}>
		<p id="kept">
			<button type="button" id="outside" onClick={() => log('outside')}>
				out
			</button>
		</p>
		<p aria-live="polite" />
		<p aria-hidden="true" />
		<Dialog id="x" />
		<Dialog id="y" inert />
		<Dialog id="z" empty returns={false} />
		<Tooltip text={() => <button type="button">inside of a portal</button>}>
			<button type="button" id="tip" />
		</Tooltip>
	</div>
);

function Menu({name, onClose}: {name: string; onClose: () => void}) {
	const {begin} = usePopoutResizePositionController();
	const session = useRef<ReturnType<typeof begin>>(null);
	return (
		<div role="menu" id={`${name}-menu`} style={{width: 150, height: 120}}>
			<button type="button" role="menuitem" id={`${name}-1`} onClick={onClose} />
			<button type="button" role="menuitem" disabled />
			<button type="button" role="menuitem" id={`${name}-3`} />
			<Popout uniqueId={`${name}-sub`} position="right-start" render={() => <i style={{display: 'block', width: 50, height: 50}} id={`${name}-deep`} />}>
				<button type="button" id={`${name}-more`}>
					more
				</button>
			</Popout>
			<button type="button" id={`${name}-drag`} onClick={() => { session.current = begin(); session.current.updateOffset({x: -20, y: 15}); }} />
			<button type="button" id={`${name}-drop`} onClick={() => session.current?.finish({x: -2000, y: 25})} />
		</div>
	);
}

const PopoutPage = observer(() => {
	const [there, setThere] = useState(true);
	const {isOpen} = usePopout('a');
	const told = (name: string) => ({onOpen: () => log(name + ' opens'), onClose: () => log(name + ' closes')});
	return (
		<div style={{height: 1500}}>
			<p>{isOpen ? 'a is open' : 'a is closed'}</p>
			<Popout uniqueId="a" position="bottom-start" {...told('a')} tooltip="What a does" tooltipPosition="left" render={({onClose}) => <Menu name="a" onClose={onClose} />}>
				<button type="button" id="a" style={at(300, 100)} aria-haspopup="menu" onClick={() => log('click')} onKeyDown={(e) => log(e.key)}>
					<b>a</b>
				</button>
			</Popout>
			<Popout uniqueId="b" position="top" animationType="none" disableBackdrop {...told('b')} onCloseRequest={(e) => (log('may close ' + e?.type), true)} render={() => <input id="b-in" />}>
				<div id="b" tabIndex={0} style={at(400, 100)}>
					words
				</div>
			</Popout>
			<Popout uniqueId="c" position="right-start" animationType="profile-slide" hoverDelay={100} zIndexBoost={5} containerClass="mine" {...told('c')} render={() => <div id="c-in" style={{width: 100, height: 60}} />}>
				<button type="button" id="c" style={at(500, 100)} />
			</Popout>
			{there && (
				<Popout uniqueId="d" position="left" freezePosition constrainHeight={false} shouldOpenOnClick={(e) => !e.shiftKey} {...told('d')} render={() => <p id="d-in">text only</p>}>
					<button type="button" id="d" style={at(600, 400)} />
				</Popout>
			)}
			<button type="button" id="gone" onClick={() => setThere(false)} />
			<Popouts />
		</div>
	);
});
export const init = () => LayerManager.init();
export const close_popouts = () => PopoutCommands.closeAll();
export const popout_facts = () => [PopoutState.isOpen('a'), PopoutState.hasDependents('a'), PopoutState.isDependentOn('a-sub', 'a'), PopoutState.requiresBackdrop(), LayerManager.isTopLayer('popout', 'a')].join(' ');

const pages = {popouts: PopoutPage, dialogs: Dialogs, tooltips: Tooltips, hovers: observer(Hovers)};
