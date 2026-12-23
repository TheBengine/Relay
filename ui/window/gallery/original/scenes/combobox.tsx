// SPDX-License-Identifier: AGPL-3.0-or-later
import {Combobox, type ComboboxOption} from '@app/features/ui/components/form/FormCombobox';
import {resolveNearestNumericOption} from '@app/features/ui/components/form/ComboboxNumericInput';
import {Form} from '@app/features/ui/components/form/Form';
import {CompactComboboxRow} from '@app/features/user/components/modals/tabs/components/CompactComboboxRow';
import {ChoiceRow} from '@app/relay/components/RelayControls';
import {useState} from 'react';
import {Controller, useForm} from 'react-hook-form';
import {log, scene} from '../scene';

const FRUITS: Array<ComboboxOption> = [
	{value: 'apple', label: 'Apple'},
	{value: 'banana', label: 'Banana'},
	{value: 'cherry', label: 'Cherry', isDisabled: true},
	{value: 'damson', label: 'Damson'},
	{value: 'elder', label: 'Elderberry with a rather long name that does not fit'},
];
const MANY: Array<ComboboxOption<number>> = Array.from({length: 40}, (_, i) => ({value: i, label: `Number ${i}`}));
const none = () => {};
const Other = ({high = false}) => <button id="other" type="button" style={high ? undefined : {marginTop: 340, display: 'block'}}>Other</button>;
/** A combobox that keeps what it is given and says so. */
const Kept = ({start = 'banana' as any, options = FRUITS as any, id = 'a', ...rest}: any) => {
	const [value, setValue] = useState(start);
	return <Combobox id={id} value={value} options={options} onChange={(v: any) => { log('change', v); setValue(v); }} {...rest} />;
};

scene('combobox/states', () => (
	<div style={{width: 300, display: 'flex', flexDirection: 'column', gap: 8}}>
		<Combobox label="Fruit" description="What to eat" value="apple" options={FRUITS} onChange={none} />
		<Combobox label={<b>Off</b>} description="Not now" value="apple" options={FRUITS} onChange={none} disabled isClearable />
		<Combobox label="Wrong" error="Pick one" value="" options={FRUITS} onChange={none} className="mine" data-flx="own" />
		<Combobox value="" options={FRUITS} onChange={none} placeholder="Pick a fruit" aria-label="Fruit" tabIndex={3} />
		<Combobox value="banana" options={FRUITS} onChange={none} isClearable isLoading density="compact" />
		<Combobox value="" options={FRUITS} onChange={none} isClearable density="compactOverlay" isSearchable={false} />
		<Combobox value="banana" options={FRUITS} onChange={none} renderValue={(o) => <i>{o?.label}!</i>} isClearable />
		<Combobox value="banana" options={FRUITS} onChange={none} renderValue={(o) => <i>{o?.label}!</i>} density="compact" />
		<Combobox value="banana" options={FRUITS} onChange={none} renderValue={(o) => <i>{o?.label}!</i>} density="compactOverlay" dir="rtl" />
	</div>
));
scene('combobox/mouse', () => <div style={{width: 300}}><Kept label="Fruit" /><Other /></div>);
scene('combobox/keys', () => <div style={{width: 300}}><Kept label="Fruit" isClearable /><Other /></div>);
scene('combobox/empty value', () => <div style={{width: 300}}><Kept start="" /></div>);
scene('combobox/typing', () => <div style={{width: 300}}><Kept isClearable onInputValueChange={(v: string) => log('input', v)} /><Other /></div>);
scene('combobox/typing not clearable', () => <div style={{width: 300}}><Kept onInputValueChange={(v: string) => log('input', v)} /></div>);
scene('combobox/clear', () => <div style={{width: 300}}><Kept isClearable onInputValueChange={(v: string) => log('input', v)} /></div>);
scene('combobox/select', () => <div style={{width: 300}}><Kept isSearchable={false} onInputValueChange={(v: string) => log('input', v)} /><Other /></div>);
scene('combobox/rendered', () => (
	<div style={{width: 300}}>
		<Kept renderValue={(o: any) => <i>{o?.label}!</i>} renderOption={(o: any, selected: boolean) => <b>{o.label}{selected ? ' (now)' : ''}</b>} isClearable />
	</div>
));
scene('combobox/rendered select', () => (
	<div style={{width: 300}}><Kept isSearchable={false} renderValue={(o: any) => <i>{o?.label}!</i>} renderOption={(o: any) => (o.value === 'apple' ? null : <b>{o.label}</b>)} /></div>
));
scene('combobox/stays open', () => <div style={{width: 300}}><Kept closeMenuOnSelect={false} blurInputOnSelect={false} /></div>);
scene('combobox/keeps focus', () => <div style={{width: 300}}><Kept blurInputOnSelect={false} /></div>);
scene('combobox/opens on focus', () => <div style={{width: 300}}><Other high /><Kept openMenuOnFocus /></div>);
scene('combobox/exact', () => <div style={{width: 300}}><Kept autoSelectExactMatch options={MANY} start={3} /><Other /></div>);
scene('combobox/exact filter', () => (
	<div style={{width: 300}}>
		<Kept autoSelectExactMatch filterOption={(o: any, input: string) => { return o.value.startsWith(input) || o.data.label === 'Damson'; }} />
		<Other />
	</div>
));
scene('combobox/from input', () => (
	<div style={{width: 300}}>
		<Kept options={MANY} start={3} autoSelectValueFromInput={(input: string) => (/^\d+$/.test(input) ? Number(input) * 2 : undefined)} />
		<Other />
	</div>
));
scene('combobox/numeric', () => <div style={{width: 300}}><Kept options={[10, 250, 1000, 48000].map((value) => ({value, label: `${value} Hz`}))} start={10} autoSelectValueFromInput={resolveNearestNumericOption} /><Other /></div>);
scene('combobox/many', () => <div style={{width: 200}}><Kept options={MANY} start={30} menuMinWidth={320} /></div>);
scene('combobox/many small', () => <div style={{width: 200}}><Kept options={MANY} start={0} maxMenuHeight={120} density="compact" wrapMenuText /></div>);
scene('combobox/many tall', () => <div style={{width: 200}}><Kept options={MANY} start={39} maxMenuHeight={null} density="compactOverlay" /></div>);
scene('combobox/wrap', () => <div style={{width: 200}}><Kept wrapMenuText menuMinWidth={100} /></div>);
scene('combobox/top', () => <div style={{width: 200, marginTop: 300}}><Kept menuPlacement="top" /></div>);
scene('combobox/top no room', () => <div style={{width: 200}}><Kept menuPlacement="top" /></div>);
scene('combobox/bottom no room', () => <div style={{width: 200, marginTop: 540}}><Kept menuPlacement="bottom" /></div>);
scene('combobox/flip', () => <div style={{width: 200, marginTop: 500}}><Kept /></div>);
scene('combobox/right edge', () => <div style={{width: 200, marginLeft: 640}}><Kept menuMinWidth={400} /></div>);
scene('combobox/loading', () => <div style={{width: 300}}><Kept options={[]} start="" isLoading /></div>);
scene('combobox/later', () => {
	const [options, setOptions] = useState<Array<ComboboxOption>>([]);
	return <div style={{width: 300}}><Kept options={options} /><button id="other" type="button" style={{marginTop: 340, display: 'block'}} onClick={() => setOptions(FRUITS)}>Load</button></div>;
});
scene('combobox/refuses', () => <div style={{width: 300}}><Combobox id="a" value="banana" options={FRUITS} onChange={(v) => log('change', v)} /></div>);
scene('combobox/two', () => <div style={{width: 300}}><Kept id="b" start="apple" /><Kept /></div>);
scene('combobox/scrolls', () => (
	<div id="box" style={{width: 300, height: 200, overflow: 'auto'}}><div style={{height: 100}} /><Kept /><div style={{height: 600}} /></div>
));
scene('combobox/rtl', () => <div style={{width: 300}} dir="rtl"><Kept dir="rtl" menuMinWidth={100} /></div>);
scene('combobox/changes', () => {
	const [n, setN] = useState(0);
	return (
		<div style={{width: 300}}>
			<Combobox id="a" value={n % 2 ? 'apple' : 'banana'} options={FRUITS} onChange={(v) => log('change', v)} disabled={n === 2} />
			<button id="other" type="button" style={{marginTop: 340, display: 'block'}} onClick={() => setN((n) => n + 1)}>Next</button>
		</div>
	);
});
scene('combobox/by key then button', () => <div style={{width: 300}}><Kept /></div>);
scene('combobox/form', () => {
	const form = useForm<{fruit: string}>({defaultValues: {fruit: 'banana'}});
	return (
		<div style={{width: 300}}>
			<Form form={form} onSubmit={async (v) => log('submit', v.fruit)}>
				<Controller name="fruit" control={form.control} render={({field}) => <Combobox id="a" label="Fruit" value={field.value} options={FRUITS} onChange={field.onChange} />} />
				<button id="other" type="submit" style={{marginTop: 340, display: 'block'}}>Save</button>
			</Form>
		</div>
	);
});
scene('combobox/rows', () => {
	const [value, setValue] = useState<string | null>('banana');
	return (
		<div style={{width: 700}}>
			<CompactComboboxRow<string | null> label="Fruit" description="What to eat" value={value} options={[{value: null, label: 'Automatic'}, ...FRUITS]} onChange={(v) => { log('change', v); setValue(v); }} dataFlx="rows.one" />
			<CompactComboboxRow label="Off" value="apple" options={FRUITS} onChange={none} disabled description="Not now" controlWidth="small" dataFlx="rows.two" className="mine" />
			<CompactComboboxRow label="None" value="" options={FRUITS} onChange={none} placeholder="Pick a fruit" action={<button type="button">Reset</button>} controlWidth="large" dataFlx="rows.three" aria-label="Which" isLoading />
		</div>
	);
});
scene('combobox/choice row', () => {
	const [value, setValue] = useState('one');
	const options = [{value: 'one', label: 'First'}, {value: 'two', label: 'Second'}, {value: 'three', label: 'Third'}];
	return (
		<div style={{width: 700}}>
			<ChoiceRow id="path" label="Path" description="Which way" value={value} options={options} onChange={(v) => { log('choice', v); setValue(v); }} />
			<ChoiceRow id="off" label="Off" value="two" options={options} disabled onChange={none} />
		</div>
	);
});
