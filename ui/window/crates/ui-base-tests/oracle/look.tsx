// The present window's own components, shown as src/look.rs shows the new ones.
import FocusRing from '@app/features/ui/focus_ring/FocusRing';
import FocusRingScope from '@app/features/ui/focus_ring/FocusRingScope';
import {type ComponentProps, useRef, useState} from 'react';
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
export const clear = () => root?.unmount();

const Named = (rest: ComponentProps<'button'>) => (
	<button type="button" id="named" {...rest}>
		named
	</button>
);

function Rings() {
	const scroller = useRef<HTMLDivElement>(null);
	const input = useRef<HTMLInputElement>(null);
	const row = useRef<HTMLLabelElement>(null);
	const forced = useRef<HTMLParagraphElement>(null);
	const own = useRef<HTMLButtonElement>(null);
	const [enabled, setEnabled] = useState(true);
	const [focused, setFocused] = useState<boolean>();
	const [wide, setWide] = useState(false);
	return (
		<div>
			<button id="enabled" type="button" onClick={() => setEnabled((x) => !x)}>enabled</button>
			<button id="focused" type="button" onClick={() => setFocused((x) => x !== true)}>focused</button>
			<button id="wide" type="button" onClick={() => setWide((x) => !x)}>wide</button>
			<div ref={scroller} style={{position: 'relative', height: 200, width: 400, overflow: 'auto'}}>
				<FocusRingScope containerRef={scroller}>
					<FocusRing offset={-2} enabled={enabled} className="extra" focusClassName="has-focus" ringClassName="mine"
						style={{color: 'red'}} data-flx="outer" onFocus={() => log('outer')} onBlur={() => log('outer-out')}>
						<button id="a" type="button" ref={own} className="own" onFocus={() => log('child')} onBlur={() => log('child-out')} data-flx="child"
							style={{borderRadius: '4px 8px', zIndex: 3, width: wide ? 200 : 100}}>a</button>
					</FocusRing>
					<FocusRing within offset={{top: 3, bottom: -4}} focusWithinClassName="within" data-flx="outer-within">
						<div tabIndex={0} id="b" style={{marginTop: 180, padding: 10}}><input id="c" /></div>
					</FocusRing>
					<FocusRing focusTarget={input} ringTarget={row} offset={1.5} focusClassName="never">
						<label ref={row} style={{display: 'block'}}><input id="d" ref={input} /></label>
					</FocusRing>
					<FocusRing focused={focused} ringTarget={forced}><p ref={forced}>forced</p></FocusRing>
					<FocusRing offset={-2} data-flx="on-component"><Named /></FocusRing>
				</FocusRingScope>
			</div>
		</div>
	);
}

const pages = {focus_ring: Rings};
