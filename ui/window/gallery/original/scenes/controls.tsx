// SPDX-License-Identifier: AGPL-3.0-or-later
import {Accordion} from '@app/features/ui/accordion/Accordion';
import {CopyButton} from '@app/features/ui/components/CopyButton';
import {FocusRingWrapper} from '@app/features/ui/components/FocusRingWrapper';
import {Pagination} from '@app/features/ui/components/Pagination';
import {Spinner} from '@app/features/ui/components/Spinner';
import {EmojiTooltipContent} from '@app/features/ui/emoji_tooltip_content/EmojiTooltipContent';
import {FloatingPaneResizeHandles} from '@app/features/ui/floating_pane';
import {KeybindHint, TooltipWithKeybind} from '@app/features/ui/keybind_hint/KeybindHint';
import FocusRingScope from '@app/features/ui/focus_ring/FocusRingScope';
import {Popout} from '@app/features/ui/popover/PopoverPopout';
import {Popouts} from '@app/features/ui/popover/PopoverPopouts';
import {ResizablePaneHandles} from '@app/features/ui/resizable_pane/ResizablePaneHandles';
import {SidePanelResizeHandle} from '@app/features/ui/resizable_pane/SidePanelResizeHandle';
import {SegmentedTabs} from '@app/features/ui/segmented_tabs/SegmentedTabs';
import {SteppedCarousel, SteppedCarouselActions} from '@app/features/ui/stepped_carousel/SteppedCarousel';
import {Tabs} from '@app/features/ui/tabs/Tabs';
import {TimelineList} from '@app/features/ui/timeline_list/TimelineList';
import {formatRoundedPercentage} from '@app/features/ui/utils/PercentageFormatting';
import {getRelativeDayLabelCapitalized, getRelativeDayLabelLower} from '@app/features/ui/utils/RelativeDayLabels';
import {formatShortRelativeTime} from '@app/features/ui/utils/ShortRelativeTimeLabels';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {useCopyLinkHandler} from '@app/lib/copy-link';
import {Queue} from '@app/lib/list/ListQueue';
import {createKeyedActionGuard} from '@app/lib/overlay/KeyedActionGuard';
import {getDeterministicPlaceholderGradient} from '@app/lib/placeholder-gradient';
import {Block, Field} from '@app/relay/components/RelayBlocks';
import {FieldError, LevelMeter, SliderRow} from '@app/relay/components/RelayControls';
import type {FlowBlock, FlowField} from '@app/relay/state/FlowTypes';
import {useLingui} from '@lingui/react';
import {PlusIcon} from '@phosphor-icons/react';
import type React from 'react';
import {type ReactNode, useRef, useState} from 'react';
import {log, scene} from '../scene';

const PICTURE = 'data:image/svg+xml,%3Csvg xmlns="http://www.w3.org/2000/svg" width="8" height="8"%3E%3Crect width="8" height="8" fill="red"/%3E%3C/svg%3E';

scene('controls/spinner', () => (
	<>
		<Spinner />
		<Spinner size="small" className="mine" />
		<Spinner size="large" />
	</>
));
scene('controls/focus-ring-wrapper', () => (
	<>
		<FocusRingWrapper>
			<button type="button" id="a" className="plain" onClick={() => log('a')}>A</button>
		</FocusRingWrapper>
		<FocusRingWrapper focusRingOffset={4} className="outer" title="Outer" style={{color: 'red', width: 80}} onClick={() => log('outer')}>
			<button type="button" id="b" className="inner" style={{width: 120}} onClick={() => log('inner')}>B</button>
		</FocusRingWrapper>
		<FocusRingWrapper focusRingEnabled={false} aria-label="Named">
			<div tabIndex={0} role="button" id="c">C</div>
		</FocusRingWrapper>
	</>
));
scene('controls/copy-button', () => (
	<>
		<CopyButton value="first text" label={{id: 'copy-code', message: 'Copy code'}} buttonClassName="c" />
		<CopyButton value="second" label={{id: 'copy-code', message: 'Copy code'}} className="a" visibleClassName="b" buttonClassName="c" iconClassName="d" />
		<CopyButton value="third" label={{id: 'copy-code', message: 'Copy code'}} buttonClassName="c" disabled />
	</>
));
scene('controls/pagination', () => {
	const [page, setPage] = useState(1);
	const jump = (next: number) => { log('page', next); setPage(next); };
	return (
		<>
			<Pagination currentPage={page} totalPages={20} visiblePageSlots={7} onJumpToPage={jump} />
			<Pagination currentPage={page} totalPages={20} visiblePageSlots={5} onJumpToPage={jump} className="mine" />
			<Pagination currentPage={2} totalPages={3} visiblePageSlots={7} onJumpToPage={jump} />
			<Pagination currentPage={10} totalPages={2000} visiblePageSlots={7} onJumpToPage={jump} disabled />
			<Pagination currentPage={1} totalPages={1} visiblePageSlots={7} onJumpToPage={jump} />
		</>
	);
});
scene('controls/tabs', () => {
	const [tab, setTab] = useState('one');
	const change = (next: string) => { log('tab', next); setTab(next); };
	return (
		<>
			<Tabs tabs={[{key: 'one', label: 'One'}, {key: 'two', label: <b>Two</b>}, {key: 'three', label: 'Three'}]} activeTab={tab} onTabChange={change} idPrefix="p" />
			<div dir="rtl">
				<Tabs tabs={[{key: 'one', label: 'One'}, {key: 'two', label: 'Two'}, {key: 'three', label: 'Three'}]} activeTab={tab} onTabChange={change} className="mine" />
			</div>
		</>
	);
});
scene('controls/segmented-tabs', () => {
	const [tab, setTab] = useState('one');
	const change = (next: string) => { log('tab', next); setTab(next); };
	const tabs = [{id: 'one', label: 'One'}, {id: 'two', label: 'Two', icon: <PlusIcon size={16} />}, {id: 'three', label: 'Three'}];
	return (
		<>
			<SegmentedTabs tabs={tabs} selectedTab={tab} onTabChange={change} ariaLabel="Views" />
			<SegmentedTabs tabs={tabs} selectedTab={tab} onTabChange={change} className="mine" semantics="radio" />
			<SegmentedTabs tabs={tabs} selectedTab="none" onTabChange={change} />
		</>
	);
});
scene('controls/keybind-hint', () => (
	<>
		<KeybindHint combo={{key: 'k', ctrlOrMeta: true}} />
		<KeybindHint combo={{key: 'ArrowUp', alt: true, shift: true}} />
		<KeybindHint combo={{key: ' ', ctrl: true, meta: true}} />
		<KeybindHint combo={{key: '', code: 'KeyM', ctrl: true, shift: true}} />
		<KeybindHint combo={{key: 'Shift', shift: true}} />
		<KeybindHint combo={{key: 'Escape'}} />
		<KeybindHint combo={{key: 'Enter'}} />
		<KeybindHint combo={{key: 'Backspace'}} />
		<KeybindHint combo={{key: 'Tab', ctrl: true}} />
		<KeybindHint combo={{key: 'F5'}} />
		<KeybindHint combo={{key: 'PageDown', alt: true}} />
		<KeybindHint combo={{key: 'Delete'}} />
		<KeybindHint combo={{key: '/', ctrlOrMeta: true}} />
		<KeybindHint combo={{key: ''}} />
		<TooltipWithKeybind label="Search" combo={{key: 'k', ctrlOrMeta: true}} />
		<TooltipWithKeybind label="Mute" hint="Hold to talk" />
		<TooltipWithKeybind label="Both" hint="And this" combo={{key: 'm', ctrl: true, shift: true}} />
		<TooltipWithKeybind label="None" hint="" combo={{key: ''}} />
	</>
));
scene('controls/warning-alert', () => (
	<>
		<WarningAlert>Only a text.</WarningAlert>
		<WarningAlert title="Careful" className="mine" data-flx="own">This <b>cannot</b> be undone.</WarningAlert>
		<WarningAlert title="More" link={{label: 'Read more', onClick: () => log('link')}} actions={<button type="button">Act</button>}>With all of it, and a text long enough that it has to go on in a second line when the window is this narrow, which it is.</WarningAlert>
	</>
));
scene('controls/timeline-list', () => (
	<>
		<TimelineList items={[{key: 'a', content: 'First'}, {key: 'b', content: <b>Second</b>}, {key: 'c', content: 'Third'}]} />
		<TimelineList ordered clampLines className="mine" data-flx="own" items={[{key: 'a', content: 'Long words again and again. '.repeat(40)}, {key: 'b', content: 'Short'}]} />
		<TimelineList items={[]} />
	</>
));
scene('controls/emoji-tooltip', () => (
	<>
		<EmojiTooltipContent emoji={<span>☺</span>} emojiUrl={PICTURE} primaryContent=":smile:" subtext="From here" />
		<EmojiTooltipContent emojiUrl={PICTURE} emojiAlt="red" emojiKey="r" primaryContent={<b>:red:</b>} className="mine" emojiClassName="own" />
		<EmojiTooltipContent emojiUrl={PICTURE} primaryContent="Ada reacted" isLoading interactive onClick={() => log('click')} />
		<EmojiTooltipContent subtext="Only this" onClick={() => log('second')} />
	</>
));

/** What moves is shown only after a press, so that the steps can wait until it stands still. */
const Later = ({children}: {children: ReactNode}) => {
	const [open, setOpen] = useState(false);
	return open ? children : <button type="button" onClick={() => setOpen(true)}>Show</button>;
};
scene('controls/accordion', () => {
	const [open, setOpen] = useState(false);
	return (
		<Later>
			<Accordion id="one" title="Plain" defaultExpanded><p>Inside one</p></Accordion>
			<Accordion id="two" title={<b>Full</b>} description="With words under it" className="mine" headerAction={<button type="button" id="act" onClick={() => log('act')}>Act</button>} onExpandedChange={(next) => log('two', next)}><p>Inside two</p></Accordion>
			<Accordion id="three" title="Compact" description="Told from outside" compact expanded={open} onExpandedChange={(next) => { log('three', next); setOpen(next); }}><p>Inside three</p></Accordion>
			<Accordion id="four" title="Stays shut" expanded={false} onExpandedChange={(next) => log('four', next)}>Never</Accordion>
		</Later>
	);
});
scene('controls/accordion-anchor', () => {
	const [open, setOpen] = useState('a');
	return (
		<div data-settings-scroll-container="" id="box" style={{height: 200, overflowY: 'auto', overflowAnchor: 'none'}}>
			{['a', 'b', 'c'].map((id) => <Accordion key={id} id={id} title={id} expanded={open === id} onExpandedChange={(next) => setOpen(next ? id : '')}><div style={{height: 300}}>Inside {id}</div></Accordion>)}
			<div style={{height: 400}} />
		</div>
	);
});
scene('controls/stepped-carousel', () => {
	const steps = ['first', 'second', 'third'];
	const [step, setStep] = useState('first');
	const [lines, setLines] = useState(1);
	const show = (next: string) => () => setStep(next);
	return (
		<Later>
			<SteppedCarousel step={step} steps={steps} ariaLabel="Steps" focusOnStepChange onStepShown={(shown) => log('shown', shown)}>
				<p>Step {step}</p>
				{step === 'second' && <><button type="button" disabled>No</button><input id="field" /></>}
				{step === 'third' && <div data-step-focus="true" tabIndex={0} style={{height: 90}}>Here</div>}
				{Array.from({length: lines}, (_, line) => <p key={line}>Line</p>)}
				<SteppedCarouselActions className="mine" id="actions"><button type="button" onClick={() => setLines(lines + 1)}>More</button></SteppedCarouselActions>
			</SteppedCarousel>
			<SteppedCarousel step={step} steps={steps} data-flx="own"><p>Again {step}</p></SteppedCarousel>
			{steps.map((name) => <button key={name} type="button" id={name} onClick={show(name)}>{name}</button>)}
		</Later>
	);
});
scene('controls/floating-pane', () => {
	const handler = (edge: string) => (e: React.PointerEvent) => log('start', edge, e.clientX);
	return (
		<>
			{(['top-left', 'top-right', 'bottom-right', 'bottom-left'] as const).map((corner) => (
				<div key={corner} style={{position: 'relative', width: 200, height: 90, margin: 20, background: '#444'}} onDoubleClick={() => log('pane')}>
					<FloatingPaneResizeHandles createResizeHandler={handler} label={`Resize ${corner}`} gripCorner={corner} onGripKeyDown={(e) => log('key', e.key)} onGripDoubleClick={() => log('double')} />
				</div>
			))}
		</>
	);
});
scene('controls/floating-pane-ring', () => {
	const box = useRef<HTMLDivElement>(null);
	const [size, setSize] = useState(100);
	return (
		<div ref={box} style={{position: 'relative', height: 400}}>
			<FocusRingScope containerRef={box}>
				<div style={{position: 'absolute', left: 50 + size, top: size, width: 200, height: 90, background: '#444'}}>
					<FloatingPaneResizeHandles createResizeHandler={() => () => {}} label="Resize" gripCorner="bottom-right" onGripKeyDown={(e) => { if (e.key === 'ArrowRight') setSize(size + 20); }} onGripDoubleClick={() => {}} />
				</div>
			</FocusRingScope>
		</div>
	);
});
const NO_HANDLERS = {} as any;
const EDGES = ['top', 'bottom', 'left', 'right', 'top-left', 'top-right', 'bottom-left', 'bottom-right'];
const EDGE_LABELS = Object.fromEntries(EDGES.map((edge) => [edge, {id: edge, message: `Resize ${edge}`}])) as any;
scene('controls/resizable-pane', () => {
	const [width, setWidth] = useState(200);
	return (
		<>
			<div style={{position: 'relative', width: 200, height: 120, margin: 20, background: '#444'}}>
				<ResizablePaneHandles labels={EDGE_LABELS} getHandleProps={(edge) => ({...NO_HANDLERS, onPointerDown: () => log('down', edge), onKeyDown: (e: React.KeyboardEvent) => log(edge, e.key)})} />
			</div>
			<div style={{position: 'absolute', insetInlineEnd: 0, width, height: 200, background: '#444'}}>
				<SidePanelResizeHandle width={width} onResize={(next) => { log('width', next); setWidth(Math.max(100, Math.min(300, next))); }} data-flx="own" />
			</div>
		</>
	);
});
scene('controls/resizable-pane-popout', () => (
	<>
		<Popouts />
		{(['bottom-start', 'right-end', 'bottom'] as const).map((place) => (
			<Popout key={place} position={place} render={() => (
				<div style={{position: 'relative', width: 200, height: 120, background: '#444'}}>
					<ResizablePaneHandles labels={EDGE_LABELS} getHandleProps={() => NO_HANDLERS} />
				</div>
			)}><button type="button" id={place} style={{margin: 80}}>{place}</button></Popout>
		))}
	</>
));
const BLOCKS: Array<FlowBlock> = [
	{kind: 'text', text: 'Text'}, {kind: 'note', text: 'Note'}, {kind: 'success', text: 'It worked'}, {kind: 'error', text: 'It did not'},
	{kind: 'warning', title: 'Careful', text: 'Think first'}, {kind: 'status', text: 'Working', busy: true}, {kind: 'status', text: 'Working…', busy: true},
	{kind: 'status', text: 'Idle', busy: false}, {kind: 'code', text: 'ABCD-1234', copy: 'abcd'}, {kind: 'code', text: 'No copy', copy: null},
	{kind: 'progress', value: 0.425, text: 'Two of five'}, {kind: 'link', text: 'Read', url: 'https://example.com/'},
];
scene('controls/relay-blocks', () => (
	<>
		{BLOCKS.map((block, index) => <Block key={index} block={block} />)}
		<FieldError error={null} />
		<FieldError error={{message: 'For all', code: 'x'} as any} field="name" />
		<FieldError error={{message: 'For the name', code: 'x', field: 'name.first'} as any} field="name" />
		<FieldError error={{message: 'For another', code: 'x', field: 'age'} as any} field="name" />
		<LevelMeter level={0.3} />
		<LevelMeter level={1.4} marker={0.5} />
		<LevelMeter level={-1} marker={0} />
	</>
));
const FIELDS: Array<FlowField> = [
	{kind: 'text', id: 'name', label: 'Name', value: 'Ada', placeholder: 'Yours', max: 8},
	{kind: 'password', id: 'secret', label: 'Password', value: '', error: 'Too short'},
	{kind: 'choice', id: 'size', label: 'Size', value: 'b', options: [{value: 'a', label: 'Small', description: 'Fits'}, {value: 'b', label: 'Large'}, {value: 'c', label: 'Huge', disabled: true}], error: 'Pick one'},
	{kind: 'check', id: 'ok', label: 'Fine', description: 'With it', value: false},
	{kind: 'number', id: 'gain', label: 'Gain', value: 3, min: 0, max: 10, unit: 'dB', default: 5},
];
scene('controls/relay-fields', () => {
	const [fields, setFields] = useState(FIELDS);
	return (
		<>
			{fields.map((field) => (
				<Field key={field.id} field={field} autoFocus={field.id === 'name'} onEnter={field.id === 'secret' ? undefined : () => log('enter')}
					onInput={(id, value) => { log(id, value); setFields(fields.map((one) => (one.id === id && id !== 'secret' ? {...one, value: id === 'name' ? String(value).toUpperCase() : value} as FlowField : one))); }} />
			))}
			<SliderRow id="share" label={<i>Share</i>} description="Of it all" value={0.5} min={0} max={1.5} factoryDefault={1} scale={100} unit="%" onChange={(value) => log('share', value)} />
			<button type="button" id="other" onClick={() => setFields(FIELDS)}>Back</button>
		</>
	);
});
class Doubling extends Queue<number, number> {
	private tries = 0;
	protected drain(message: number, complete: (retry: {retryAfter?: number} | null, result?: number) => void) {
		log('drain', message);
		if (message === 2 && this.tries++ === 0) complete({});
		else complete(null, message * 2);
		return undefined;
	}
}
scene('controls/helpers', () => {
	const {i18n} = useLingui();
	const [guard] = useState(createKeyedActionGuard);
	const copy = useCopyLinkHandler('https://example.com/a');
	const copyNothing = useCopyLinkHandler('');
	const minute = 60000;
	const ages = [10, 90, 3 * 3600, 2 * 86400, 9 * 86400, 60 * 86400, 800 * 86400].map((age) => Date.now() - age * 1000);
	return (
		<>
			{['', 'device', 'a', 'b', 'c', 'seven', 'Æble 😀'].map((seed) => (
				<div key={seed}>
					<div style={{height: 24, background: getDeterministicPlaceholderGradient(seed).background}} />
					{getDeterministicPlaceholderGradient(seed).background as string}
				</div>
			))}
			<p>{[0, 12.5, -2.5, 99.6, 1234].map((value) => formatRoundedPercentage('da', value)).join(' | ')}</p>
			<p>{[-1, 0, 1, 5, -40].map((day) => `${getRelativeDayLabelLower('da', day)} ${getRelativeDayLabelCapitalized('en-US', day)}`).join(' | ')}</p>
			<p>{ages.map((age) => formatShortRelativeTime(i18n, age)).join(' | ')} {formatShortRelativeTime(i18n, Date.now() - minute / 9, '1m')}</p>
			<button type="button" id="queue" onClick={() => { const queue = new Doubling(); [1, 2, 3].forEach((n) => queue.enqueue(n, (result) => log('result', result))); log('waiting', queue.queueLength, queue.peek()); }}>Queue</button>
			<button type="button" id="begin" onClick={() => log('begin', guard.begin('a'), guard.begin('b'))}>Begin</button>
			<button type="button" id="release" onClick={() => { guard.release('a'); guard.scheduleRelease('b'); }}>Release</button>
			<button type="button" id="copy" onClick={async () => log('copied', await copy(), await copyNothing())}>Copy</button>
		</>
	);
});
