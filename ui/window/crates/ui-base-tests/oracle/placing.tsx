// The present window's own components, shown as src/placing/pages.rs shows the new ones.
import {menu} from '@app/features/ui/state/ContextMenu';
import KeyboardMode from '@app/features/ui/state/KeyboardMode';
import {HoverFloatingTooltipSurface} from '@app/features/ui/tooltip/HoverFloatingTooltipSurface';
import {HoverFloatingTooltipTrigger} from '@app/features/ui/tooltip/HoverFloatingTooltipTrigger';
import {Tooltip} from '@app/features/ui/tooltip/Tooltip';
import {useHoverFloatingTooltip} from '@app/features/ui/tooltip/useHoverFloatingTooltip';
import {observer} from 'mobx-react-lite';
import {useState} from 'react';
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

const pages = {tooltips: Tooltips, hovers: observer(Hovers)};
