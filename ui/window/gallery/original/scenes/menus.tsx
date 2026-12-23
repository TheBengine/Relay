// SPDX-License-Identifier: AGPL-3.0-or-later
import {CheckboxItem, ContextMenu, MenuGroupLabel, MenuItem as PlainItem, SubMenu} from '@app/features/ui/action_menu/ContextMenu';
import * as MenuIcons from '@app/features/ui/action_menu/ContextMenuIcons';
import {DataMenuRenderer} from '@app/features/ui/action_menu/DataMenuRenderer';
import {MenuGroup} from '@app/features/ui/action_menu/MenuGroup';
import {MenuGroups} from '@app/features/ui/action_menu/MenuGroups';
import {MenuItem} from '@app/features/ui/action_menu/MenuItem';
import {MenuItemRadio} from '@app/features/ui/action_menu/MenuItemRadio';
import {MenuItemSlider} from '@app/features/ui/action_menu/MenuItemSlider';
import {SearchProviderContextMenuItems} from '@app/features/ui/action_menu/items/SearchProviderMenuItems';
import {buildSearchProviderSheetItems, getSearchProviderMenuState} from '@app/features/ui/action_menu/items/SearchProviderMenuUtils';
import * as ContextMenuCommands from '@app/features/ui/commands/ContextMenuCommands';
import {useContextMenuTrigger} from '@app/features/ui/hooks/useContextMenuTrigger';
import LayerManager from '@app/features/ui/state/LayerManager';
import {BellIcon, PencilIcon, TrashIcon} from '@phosphor-icons/react';
import {type ReactNode, useState} from 'react';
import {log, scene} from '../scene';

LayerManager.init();

/** A place to click with the right button, and the menu layer of the window. */
const Page = ({children, menu, style}: {children?: ReactNode; menu: () => ReactNode; style?: object}) => (
	<>
		<button id="before" type="button">Before</button>
		<div id="area" tabIndex={0} style={{width: 852, height: 540, background: '#223', ...style}} onContextMenu={(e) => ContextMenuCommands.openFromEvent(e, menu, {onClose: () => log('closed')})}>
			{children}
		</div>
		<ContextMenu />
	</>
);

const plain = () => (
	<MenuGroup>
		<MenuItem onClick={() => log('open')}>Open</MenuItem>
		<MenuItem onClick={(e: any) => log(`edit ${Boolean(e.shiftKey)} ${e.type}`)}>Edit</MenuItem>
		<MenuItem onClick={() => log('stay')} closeOnSelect={false}>Stay open</MenuItem>
	</MenuGroup>
);
scene('menus/plain', () => <Page menu={plain} />);
scene('menus/dismiss', () => <Page menu={plain} />);
scene('menus/keys', () => (
	<Page
		menu={() => (
			<>
				<MenuGroup>
					<MenuItem disabled>Away</MenuItem>
					<MenuItem onClick={() => log('bold')}>Bold</MenuItem>
					<MenuItem onClick={() => log('blue')}>Blue</MenuItem>
					<MenuItem onClick={() => log('blue sky')}>Blue sky</MenuItem>
					<MenuItem disabled onClick={() => log('off')}>Cut</MenuItem>
				</MenuGroup>
				<MenuGroup>
					<MenuItem onClick={() => log('delete')}>Delete</MenuItem>
					<MenuItem onClick={() => log('quote')} shortcut="q" closeOnSelect={false}>Mention</MenuItem>
				</MenuGroup>
			</>
		)}
	/>
));

const groups = () => (
	<>
		<MenuGroup>
			<MenuGroupLabel>Channel</MenuGroupLabel>
			<MenuItem icon={<PencilIcon size={18} />} onClick={() => log('rename')}>Rename</MenuItem>
			<MenuItem icon={<BellIcon size={18} />} hint="Until you turn it back on" onClick={() => log('mute')}>Mute</MenuItem>
			<MenuItem icon={<BellIcon size={18} />} disabled onClick={() => log('off')}>Not now</MenuItem>
		</MenuGroup>
		<MenuGroup>{null}</MenuGroup>
		<MenuGroup>
			<MenuItem shortcut="c">Copy text</MenuItem>
			<PlainItem label="Own label" className="mine" danger />
		</MenuGroup>
		<MenuGroup>
			<MenuItem icon={<TrashIcon size={18} />} danger onClick={() => log('delete')}>Delete channel</MenuItem>
			<MenuItem danger disabled hint="Only the owner can">Delete all</MenuItem>
		</MenuGroup>
	</>
);
scene('menus/groups', () => <Page menu={groups} />);

const Ticks = () => {
	const [on, setOn] = useState(true), [sound, setSound] = useState(false), [pick, setPick] = useState('all');
	return (
		<>
			<MenuGroup>
				<CheckboxItem checked={on} onCheckedChange={(v) => { log(`on ${v}`); setOn(v); }}>Show names</CheckboxItem>
				<CheckboxItem label="Sound" checked={sound} danger onCheckedChange={(v) => { log(`sound ${v}`); setSound(v); }} />
				<CheckboxItem checked disabled onCheckedChange={() => log('off')}>Fixed</CheckboxItem>
				<CheckboxItem checked={false} closeOnChange onCheckedChange={(v) => log(`last ${v}`)}>Close after</CheckboxItem>
			</MenuGroup>
			<MenuGroups>
				<MenuGroup>
					{['all', 'mentions', 'none'].map((v) => <MenuItemRadio key={v} selected={pick === v} onSelect={() => { log(v); setPick(v); }}>{v}</MenuItemRadio>)}
					<MenuItemRadio selected={false} disabled label="Not this" onSelect={() => log('off')} />
					<MenuItemRadio selected={false} icon={<BellIcon size={16} />} closeOnSelect onSelect={() => log('bell')}>Bell</MenuItemRadio>
				</MenuGroup>
				<p>Left out</p>
			</MenuGroups>
		</>
	);
};
scene('menus/ticks', () => <Page menu={() => <Ticks />} />);
scene('menus/ticks-keys', () => <Page menu={() => <Ticks />} />);

const nested = () => (
	<>
		<MenuGroup>
			<MenuItem onClick={() => log('first')}>First</MenuItem>
			<SubMenu label="Invite to" hint="A community">
				<MenuGroup>
					<MenuItem onClick={() => log('garden')}>Garden</MenuItem>
					<MenuItem onClick={() => log('office')}>Office</MenuItem>
					<SubMenu label="More" render={() => (
						<MenuGroup>
							<MenuItem onClick={() => log('attic')}>Attic</MenuItem>
							<MenuItem onClick={() => log('cellar')}>Cellar</MenuItem>
						</MenuGroup>
					)} />
				</MenuGroup>
			</SubMenu>
			<SubMenu label="Mute" onTriggerSelect={() => log('mute')} danger>
				<MenuItem onClick={() => log('hour')}>For an hour</MenuItem>
			</SubMenu>
			<SubMenu label="Closed" disabled><MenuItem>Never seen</MenuItem></SubMenu>
			<MenuItem onClick={() => log('last')}>Last</MenuItem>
		</MenuGroup>
	</>
);
scene('menus/nested-mouse', () => <Page menu={nested} />);
scene('menus/nested-triangle', () => <Page menu={nested} />);
scene('menus/nested-keys', () => <Page menu={nested} />);
scene('menus/nested-escape', () => <Page menu={nested} />);
scene('menus/nested-edges', () => <Page menu={nested} />);
scene('menus/nested-click', () => <Page menu={nested} />);
scene('menus/edges', () => <Page menu={groups} />);

const long = () => <MenuGroup>{Array.from({length: 40}, (_, i) => <MenuItem key={i} onClick={() => log(`${i}`)}>{`Row ${i} of a long menu`}</MenuItem>)}</MenuGroup>;

const Commands = () => {
	const {isOpen, withTracking} = useContextMenuTrigger();
	return (
		<>
			<button id="own" type="button" className={isOpen ? 'open' : ''} onClick={(e) => ContextMenuCommands.openFromEvent(e, plain, withTracking())}>Own</button>
			<div style={{display: 'flex', gap: 100, margin: '200px 250px 0'}}>
				<button id="below" type="button" onClick={(e) => ContextMenuCommands.openFromElementBottomRight(e, plain)}>Below</button>
				<button id="above-right" type="button" onClick={(e) => ContextMenuCommands.openAboveElementBottomRight(e, plain)}>Above</button>
				<button id="above-left" type="button" onClick={(e) => ContextMenuCommands.openAboveElementBottomLeft(e, plain, {gutter: 20})}>Above</button>
				<button id="beside" type="button" onClick={(e) => ContextMenuCommands.openFromElementLeftStart(e, plain)}>Beside</button>
			</div>
			<button id="centre" type="button" onClick={(e) => ContextMenuCommands.openForElement(e.currentTarget, plain, {config: {onClose: () => log('centre closed')}})}>Centre</button>
			<button id="point" type="button" onClick={() => ContextMenuCommands.openAtPoint({x: 300, y: 300}, plain, {returnFocus: false, onBackdropMouseDown: () => { log('backdrop'); return true; }})}>Point</button>
			<button id="soon" type="button" onClick={() => setTimeout(() => ContextMenuCommands.close(), 700)}>Soon</button>
			<ContextMenu />
		</>
	);
};
scene('menus/commands', () => <Commands />);
scene('menus/commands-keys', () => <Commands />);

const Moving = () => {
	const [x, setX] = useState(20);
	return (
		<>
			<button id="track" type="button" style={{position: 'absolute', left: x, top: 100}} onClick={(e) => { ContextMenuCommands.openFromElementBottomRight(e, plain); setTimeout(() => setX(260), 300); }}>Follow me</button>
			<ContextMenu />
		</>
	);
};
scene('menus/tracking', () => <Moving />);

const Data = () => {
	const [on, setOn] = useState(false), [size, setSize] = useState('small');
	return (
		<DataMenuRenderer
			excludeLabels={['Hidden', 'Hidden too']}
			groups={[
				{items: [
					{icon: <PencilIcon size={18} />, label: 'Edit', onClick: () => log('edit')},
					{label: 'Hidden', onClick: () => log('hidden')},
					{label: 'With a hint', hint: 'More about it', onClick: () => log('hint')},
					{label: 'Not now', disabled: true, onClick: () => log('off')},
				]},
				{items: [{label: 'Hidden too', onClick: () => undefined}]},
				{items: [
					{label: 'Compact', checked: on, onChange: (v: boolean) => { log(`compact ${v}`); setOn(v); }},
					{label: 'Small', selected: size === 'small', onSelect: () => setSize('small')},
					{label: 'Large', selected: size === 'large', onSelect: () => setSize('large')},
					{label: 'Move to', onTriggerSelect: () => log('move'), items: [
						{label: 'Top', onClick: () => log('top')},
						{label: 'Hidden', onClick: () => log('hidden')},
						{label: 'Folder', items: [{label: 'One', onClick: () => log('one')}]},
					]},
				]},
				{items: [{icon: <TrashIcon size={18} />, label: 'Delete', danger: true, onClick: () => log('delete')}]},
			]}
		/>
	);
};
scene('menus/data', () => <Page menu={() => <Data />} />);

const engines = [{id: 'a', name: 'Alpha'}, {id: 'b', name: 'Beta'}, {id: 'c', name: 'Gamma'}];
const search = {defaultLabel: 'Search the web', renderIcon: () => <PencilIcon size={20} />, onDefaultSearch: () => log('default'), onSearchWithEngine: (e: {id: string}) => log(e.id)};
const some = getSearchProviderMenuState({enabledEngines: engines, defaultEngine: engines[0], nonDefaultEnabledEngines: engines.slice(1)});
const noDefault = getSearchProviderMenuState({enabledEngines: engines, defaultEngine: null, nonDefaultEnabledEngines: engines.slice(1)});
scene('menus/search', () => (
	<Page
		menu={() => (
			<>
				<MenuGroup><SearchProviderContextMenuItems state={some} {...search} /></MenuGroup>
				<MenuGroup><SearchProviderContextMenuItems state={noDefault} {...search} /></MenuGroup>
				<DataMenuRenderer groups={[{items: [...buildSearchProviderSheetItems(some, {...search, defaultSubtext: 'Default'}), ...buildSearchProviderSheetItems(noDefault, {...search, defaultSubtext: 'Default'})]}]} />
			</>
		)}
	/>
));

const {CreateThreadIcon: _thread, CrosspostIcon: _crosspost, ...icons} = MenuIcons as Record<string, any>;
scene('menus/icons', () => (
	<>
		{Object.keys(icons).sort().map((name) => { const Icon = icons[name]; return <Icon key={name} />; })}
		<icons.EditIcon size={20} weight="bold" /><icons.DeleteIcon size={20} weight="bold" className="mine" />
		<icons.SearchIcon size={24} weight="thin" className="mine" /><icons.NextIcon className="mine" />
		<icons.BookmarkIcon filled /><icons.FavoriteIcon filled /><icons.CollapseCategoryIcon collapsed />
	</>
));

const Sliders = () => {
	const [volume, setVolume] = useState(80);
	return (
		<>
			<MenuGroup><MenuItem>Mute</MenuItem></MenuGroup>
			<MenuGroup>
				<MenuItemSlider label="Volume" value={volume} minValue={0} maxValue={200} onChange={(v) => { log(`volume ${v}`); setVolume(v); }} />
				<MenuItemSlider label="Size" value={3} minValue={1} maxValue={5} step={2} onFormat={(v) => `${v} of 5`} onChange={(v) => log(`size ${v}`)} />
				<MenuItemSlider label="Fixed" value={50} disabled onChange={() => log('off')} />
			</MenuGroup>
		</>
	);
};
scene('menus/sliders', () => <Page menu={() => <Sliders />} />);
// Last, because what differs leaves a menu open for the scenes after it.
scene('menus/long', () => <Page menu={long} />);
scene('menus/long-submenu', () => <Page menu={() => <MenuGroup><SubMenu label="Forward to">{long()}</SubMenu></MenuGroup>} />);
