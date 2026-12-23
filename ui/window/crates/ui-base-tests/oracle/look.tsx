// The present window's own components, shown as src/look.rs shows the new ones.
import Accessibility from '@app/features/accessibility/state/Accessibility';
import {ScreenReaderAnnouncer} from '@app/features/accessibility/components/ScreenReaderAnnouncer';
import ScreenReaderAnnouncements from '@app/features/accessibility/state/ScreenReaderAnnouncements';
import {findTabbableOutside, getTabbableElements} from '@app/features/accessibility/utils/FocusableElements';
import * as Jump from '@app/features/accessibility/utils/JumpSections';
import {openContextMenuForFocusedElement} from '@app/features/accessibility/utils/KeyboardContextMenu';
import FocusRing from '@app/features/ui/focus_ring/FocusRing';
import FocusRingScope from '@app/features/ui/focus_ring/FocusRingScope';
import {fields} from '@app/features/user/state/SyncedField';
import {ExistsPage, ThemePage} from './look_theme';
import {KeyboardModeListener} from '@app/features/app/components/layout/KeyboardModeListener';
import {useDocumentClassToggle} from '@app/features/app/hooks/useDocumentClassToggle';
import {usePlatformClasses} from '@app/features/app/hooks/usePlatformClasses';
import WindowsFont from '@app/features/theme/state/WindowsFont';
import FocusRingManager from '@app/features/ui/focus_ring/FocusRingManager';
import KeyboardMode from '@app/features/ui/state/KeyboardMode';
import {observer} from 'mobx-react-lite';
import {type ComponentProps, useEffect, useRef, useState} from 'react';
import {flushSync} from 'react-dom';
import {createRoot, type Root} from 'react-dom/client';

let root: Root | undefined;
const lines: Array<string> = [];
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

function JumpPage() {
	const handled = useRef<HTMLDivElement>(null);
	useEffect(() => Jump.registerJumpSectionFocusHandler(handled.current!, () => (document.getElementById('h2')!.focus(), true)), []);
	useEffect(() => Jump.installJumpSectionFocusMemory(), []);
	return (
		<div onContextMenu={(e) => { log(`menu ${(e.target as Element).id} ${e.clientX},${e.clientY},${e.button}`); if ((e.target as Element).id === 'c1') e.preventDefault(); }}>
			<div data-jump-section="messages"><a id="m0">no link</a><button id="m1" type="button">m1</button><a id="m2" href="#">m2</a></div>
			<div data-jump-section="channels" tabIndex={-1} id="c"><button id="c1" type="button">c1</button><div aria-selected="true"><button id="c2" type="button">c2</button></div></div>
			<div data-jump-section="composer" inert><input id="i1" /></div>
			<div data-jump-section="other"><div data-jump-section-entry=""><input type="hidden" id="o0" /><input id="o1" /></div><div data-jump-section="nested"><button id="n1" type="button">n1</button></div></div>
			<div data-jump-section="communities" ref={handled}><button id="h1" type="button">h1</button><button id="h2" type="button">h2</button></div>
			<div data-jump-section="user-area" style={{display: 'none'}}><button id="u1" type="button">u1</button></div>
			<ScreenReaderAnnouncer />
		</div>
	);
}

/** src/look.rs has the same. */
export const act = (what: string) => {
	const result = ((): unknown => {
		switch (what) {
			case 'next': return Jump.moveToAdjacentJumpSection(1);
			case 'previous': return Jump.moveToAdjacentJumpSection(-1);
			case 'lost': return Jump.focusJumpSectionIfFocusLost('messages');
			case 'menu': return openContextMenuForFocusedElement();
			case 'say': return ScreenReaderAnnouncements.announce('hello');
			case 'tabbable': return getTabbableElements(document.querySelector('main')!).map((x) => x.id).join();
			case 'outside': return ['c', 'h1', 'm1'].flatMap((id) => (['before', 'after'] as const).map((way) => findTabbableOutside(document.getElementById(id)!, way)?.id)).join();
			default: return Jump.focusJumpSection(what as never);
		}
	})();
	log(`${what}=${result ?? ''} ${document.activeElement?.id}`);
};

const KeyboardPage = observer(({path}: {path: string}) => {
	const box = useRef<HTMLTextAreaElement>(null);
	Object.assign(window, {path, intro: () => log('intro'), focus_box: () => (log('message box'), box.current!.focus())});
	useDocumentClassToggle('reduced-motion', Accessibility.useReducedMotion);
	useDocumentClassToggle('unfocused-fully-interactive', Accessibility.stayInteractiveWhenUnfocused);
	useDocumentClassToggle('windows-fluxer-sans', WindowsFont.useFluxerSans);
	usePlatformClasses('linux', false);
	return (
		<div>
			<KeyboardModeListener />
			<i>{`${KeyboardMode.keyboardModeEnabled} ${FocusRingManager.ringsEnabled}`}</i>
			<button id="b1" type="button">b1</button><p id="p">text</p><input id="i1" /><input id="k1" type="checkbox" />
			<div role="dialog"><button id="d1" type="button">d1</button></div>
			<textarea id="box" ref={box} data-channel-textarea="" onKeyDown={(e) => { if (e.key === 'Tab' && box.current!.value) e.preventDefault(); }} />
		</div>
	);
});

export * from './look_theme';

const pages = {focus_ring: Rings, jump: JumpPage, theme_exists: ExistsPage, theme: () => <ThemePage into={lines} />, keyboard_mode: () => <KeyboardPage path="/channels/@me" />, keyboard_mode_auth: () => <KeyboardPage path="/login" />};

/** Changes settings and answers what they are then; src/look.rs has the same. */
export const settings = (patch: string) => {
	const {synced, larger, ...data} = JSON.parse(patch);
	if (larger !== undefined) void Accessibility.adjustZoom(larger ? 1 : -1);
	if (synced) fields.get('accessibility').config.applyMessage(Accessibility, {...fields.get('accessibility').config.toMessage(Accessibility), ...Object.fromEntries(Object.entries(synced).map(([name, value]) => [name, value ?? undefined]))});
	if (Object.keys(data).length > 0) Accessibility.updateSettings(data);
	const {fontSize, messageGutter, messageGroupSpacing, compactMessageGroupSpacing, saturationFactor, ttsRate, zoomLevel, customThemeCss} = Accessibility;
	const {customThemeCssSyncAcrossDevices, showNeko, keepNekoStill, showVideoSeekPreviewThumbnails, useReducedMotion, reducedMotionOverride} = Accessibility;
	return JSON.stringify([fontSize, messageGutter, messageGroupSpacing, compactMessageGroupSpacing, saturationFactor, ttsRate, zoomLevel, customThemeCss,
		customThemeCssSyncAcrossDevices, showNeko, keepNekoStill, showVideoSeekPreviewThumbnails, useReducedMotion, reducedMotionOverride]);
};
