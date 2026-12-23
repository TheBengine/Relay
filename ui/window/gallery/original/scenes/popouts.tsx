// SPDX-License-Identifier: AGPL-3.0-or-later
import {SearchableListPopout, type SearchableListPopoutSection} from '@app/features/ui/popover/searchable_list_popout/SearchableListPopout';
import {Popout} from '@app/features/ui/popover/PopoverPopout';
import {Popouts} from '@app/features/ui/popover/PopoverPopouts';
import {useMemo, useState} from 'react';
import {log, scene} from '../scene';

const FRUIT = ['Apple', 'apple pie', 'Pineapple', 'grape', 'Big Apple', 'A Pretty Place', 'éclair', 'Eclair au chocolat', 'blue-green', 'banana'];
const PEOPLE = ['Ann', 'Bob', 'Čapek', 'Dan Apple'];
const items = (names: Array<string>, chosen: string | null, choose: (name: string) => void) =>
	names.map((name) => ({
		id: name.replaceAll(' ', '_'), ariaLabel: `Choose ${name}`, searchValues: [name, `id${name.length}`], isSelected: name === chosen,
		render: ({isActive, isSelected}: {isActive: boolean; isSelected: boolean}) => <span>{name}{isActive ? ' <' : ''}{isSelected ? ' *' : ''}</span>,
		onSelect: () => { log('chosen', name); choose(name); },
		onContextMenu: name === 'grape' ? (e: React.MouseEvent) => { e.preventDefault(); log('menu', name); } : undefined,
	}));
const useSections = (first: string | null): Array<SearchableListPopoutSection> => {
	const [chosen, setChosen] = useState(first);
	return useMemo(() => [{id: 'fruit', heading: <b>Fruit</b>, items: items(FRUIT, chosen, setChosen)}, {id: 'people', items: items(PEOPLE, chosen, setChosen)}, {id: 'none', heading: 'Nobody', items: []}], [chosen]);
};
const texts = {placeholder: 'Search', searchInputAriaLabel: 'Search fruit', listAriaLabel: 'Fruit and people', noResultsLabel: <i>No matches</i>};

scene('popouts/searchable-list', () => <SearchableListPopout {...texts} sections={useSections(null)} onSearchQueryChange={(q) => log('query', q)} />);
scene('popouts/searchable-list-chosen', () => {
	const sections = useSections('banana');
	return <SearchableListPopout {...texts} sections={sections} onRequestClose={() => log('close')} defaultSearchQuery="a" className="a" searchClassName="b" scrollerClassName="c" sectionClassName="d" sectionHeadingClassName="e" optionClassName="f" emptyStateClassName="g" />;
});
scene('popouts/searchable-list-outside', () => {
	const all = useSections(null);
	const [query, setQuery] = useState('');
	const sections = useMemo(() => (query === 'no' ? [] : query ? all.slice(1) : all), [all, query]);
	return <SearchableListPopout {...texts} sections={sections} disableInternalFiltering onSearchQueryChange={setQuery} />;
});
scene('popouts/searchable-list-opened', () => {
	const sections = useSections(null);
	return <><Popouts /><Popout position="bottom-start" render={({onClose}) => <SearchableListPopout {...texts} sections={sections} onRequestClose={onClose} />}><button type="button" id="open">open</button></Popout></>;
});
