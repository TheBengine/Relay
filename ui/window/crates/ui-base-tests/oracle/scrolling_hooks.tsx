// The present window's shared hooks, shown as src/scrolling/hooks_page.rs shows the new ones.
import {useContextMenuHoverState} from '@app/features/app/hooks/useContextMenuHoverState';
import {useCursorAtEnd} from '@app/features/app/hooks/useCursorAtEnd';
import {useHover} from '@app/features/app/hooks/useHover';
import {useListNavigation} from '@app/features/app/hooks/useListNavigation';
import {useRovingFocusList} from '@app/features/app/hooks/useRovingFocusList';
import {useSearchInputAutofocus} from '@app/features/app/hooks/useSearchInputAutofocus';
import {useElementOverflow} from '@app/features/app/hooks/useTextOverflow';
import {useDebouncedAsyncResource} from '@app/features/platform/hooks/useDebouncedAsyncResource';
import {useHoverDeferredOrderedItems} from '@app/features/ui/hooks/UseHoverDeferredOrderedItems';
import {useContextMenuTrigger} from '@app/features/ui/hooks/useContextMenuTrigger';
import {LayoutHoldScopeContext, useClearedOnInput, useLayoutHeldUntilInput} from '@app/features/ui/hooks/useLayoutHeldUntilInput';
import {useScrollAnchor} from '@app/features/ui/hooks/useScrollAnchor';
import {useTextOverflow} from '@app/features/ui/hooks/useTextOverflow';
import {useMemo, useRef, useState} from 'react';
import {flushSync} from 'react-dom';

const g = globalThis as any;
const log = (line: string) => void g.lines.push(line);
const useValue = <T,>(name: string, first: T, read: (text: string) => T): T => {
	const [value, set] = useState(first);
	(g.setters ??= {})[name] = (text: string) => flushSync(() => set(() => read(text)));
	return value;
};
const words = (text: string) => (text === '' ? [] : text.split(','));
const yes = (text: string) => text === 'on';
const maybe = (text: string) => text || null;
g.addEventListener('cmd', (event: any) => {
	const at = event.detail.indexOf(' ');
	const [name, argument] = at < 0 ? [event.detail, ''] : [event.detail.slice(0, at), event.detail.slice(at + 1)];
	(g.setters?.[name] ?? g.actions?.[name])?.(argument);
});
const action = (name: string, run: (text: string) => void) => void ((g.actions ??= {})[name] = (text: string) => flushSync(() => run(text)));

function Roving() {
	const items = useValue('items', words('a,b!,c*,d'), words);
	const enabled = useValue('roving', true, yes);
	const ref = useRovingFocusList<HTMLDivElement>({focusableSelector: '[data-item]', enabled});
	return (
		<div ref={ref} id="roving">
			<input id="field" />
			{items.map((x) => <button key={x[0]} id={`item-${x[0]}`} type="button" data-item="" disabled={x.endsWith('!')} aria-current={x.endsWith('*') ? 'page' : undefined}>{x}</button>)}
		</div>
	);
}
function Cut({id, text, vertical, range}: {id: string; text: string; vertical?: boolean; range?: boolean}) {
	const ref = useRef<HTMLDivElement>(null);
	const [node, setNode] = useState<HTMLElement | null>(null);
	const cut = useTextOverflow(ref, {content: text, checkVertical: vertical, measureTextRange: range});
	const plain = useElementOverflow(node, vertical ? 'both' : 'horizontal');
	return (
		<div data-cut={`${cut} ${plain}`} ref={setNode} style={{width: 'var(--w)', overflow: 'hidden'}}>
			<div id={id} ref={ref} style={{width: 'var(--w)', height: 20, font: '16px/20px monospace', overflow: 'hidden', whiteSpace: vertical ? 'normal' : 'nowrap', textOverflow: 'ellipsis'}}>{text}</div>
		</div>
	);
}
function Held() {
	const value = useValue('banner', null as string | null, maybe);
	const immediate = useValue('immediate', false, yes);
	const active = useValue('active', false, yes);
	const shown = useLayoutHeldUntilInput(value, immediate);
	useClearedOnInput(active, () => log('cleared'));
	return <p id="held">{shown ?? 'nothing'}</p>;
}
function Deferred() {
	const items = useValue('order', words('a,b,c'), words);
	const hovering = useValue('over', false, yes);
	const release = useValue('release', '', (x) => x);
	const shown = useHoverDeferredOrderedItems({items, getKey: firstLetter, isHoveringDynamicItem: hovering, releaseToken: release});
	return <p id="order">{shown.join(' ')}</p>;
}
const firstLetter = (x: string) => x[0]!;
function Anchored() {
	const above = useValue('above', 100, Number);
	const {anchorRef, anchor} = useScrollAnchor<HTMLButtonElement>();
	action('hold', () => anchor());
	return (
		<div id="scroll" style={{height: 200, overflowY: 'auto', overflowAnchor: 'none'}}>
			<div style={{height: above}} /><button ref={anchorRef} type="button">anchor</button><div style={{height: 900}} />
		</div>
	);
}
function List() {
	const count = useValue('count', 3, Number);
	const list = useListNavigation({itemCount: count, initialIndex: 1});
	action('go', (x) => list.handleKeyboardNavigation(x as any));
	action('mouse', (x) => (x ? list.handleMouseEnter(Number(x)) : list.handleMouseLeave()));
	action('reset', () => list.reset());
	return <p id="list">{list.keyboardFocusIndex} {list.hoverIndexForRender}</p>;
}
function Fields() {
	const text = useValue('text', 'some text', (x) => x);
	const search = useRef<HTMLInputElement>(null);
	const hovered = useRef<HTMLDivElement>(null);
	const end = useCursorAtEnd<HTMLInputElement>();
	const [hover, isHovering] = useHover(20);
	const menu = useContextMenuTrigger();
	const looksHovered = useContextMenuHoverState(hovered, useValue('menus', true, yes));
	useSearchInputAutofocus(search);
	action('open', (x) => void (g[`close${x}`] = menu.withTracking({onClose: () => log(`closed${x}`)} as any).onClose));
	action('close', (x) => g[`close${x}`]());
	action('menu', (x) => g.menuTarget.set(x ? document.getElementById(x) : null));
	return (
		<div>
			<input id="search" ref={search} /><input id="end" ref={end} value={text} readOnly />
			<div id="hover" ref={hover} style={{width: 100, height: 30}}>{String(isHovering)}</div>
			<div ref={hovered}><b id="inner">{String(looksHovered)}</b></div><i id="menu">{String(menu.isOpen)}</i>
		</div>
	);
}
function Loaded() {
	const input = useValue('load', null as string | null, maybe);
	const request = useMemo(() => input === null ? null : {input, load: async (x: string, signal: AbortSignal) => {
		log(`load ${x}`); signal.addEventListener('abort', () => log(`abort ${x}`)); await new Promise((r) => setTimeout(r, 50)); if (x === 'bad') throw Error(x); return x.toUpperCase(); }}, [input]);
	const resource = useDebouncedAsyncResource(request, 40, (e, x) => log(`error ${x}`));
	return <p id="loaded">{resource ? `${resource.status} ${resource.input} ${resource.value ?? '-'}` : 'none'}</p>;
}
export function HooksPage() {
	const scope = useRef<HTMLDivElement>(null);
	const text = useValue('cut', 'short', (x) => x);
	return (
		<main>
			<Fields /><Roving /><button id="outside" type="button">outside</button>
			<div ref={scope}><button id="inside" type="button">inside</button><LayoutHoldScopeContext.Provider value={scope}><Held /></LayoutHoldScopeContext.Provider></div>
			<Cut id="one" text={text} /><Cut id="two" text={text} vertical /><Cut id="three" text={text} range />
			<Deferred /><Anchored /><List /><Loaded />
		</main>
	);
}
