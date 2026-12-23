// SPDX-License-Identifier: AGPL-3.0-or-later
import {CopyButton} from '@app/features/ui/components/CopyButton';
import {FocusRingWrapper} from '@app/features/ui/components/FocusRingWrapper';
import {Pagination} from '@app/features/ui/components/Pagination';
import {Spinner} from '@app/features/ui/components/Spinner';
import {EmojiTooltipContent} from '@app/features/ui/emoji_tooltip_content/EmojiTooltipContent';
import {KeybindHint, TooltipWithKeybind} from '@app/features/ui/keybind_hint/KeybindHint';
import {SegmentedTabs} from '@app/features/ui/segmented_tabs/SegmentedTabs';
import {Tabs} from '@app/features/ui/tabs/Tabs';
import {TimelineList} from '@app/features/ui/timeline_list/TimelineList';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {PlusIcon} from '@phosphor-icons/react';
import {useState} from 'react';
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
