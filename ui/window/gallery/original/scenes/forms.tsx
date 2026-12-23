// SPDX-License-Identifier: AGPL-3.0-or-later
import DeveloperOptions from '@app/features/devtools/state/DeveloperOptions';
import {CharacterCountAnnouncer} from '@app/features/ui/character_counter/CharacterCountAnnouncer';
import {Checkbox} from '@app/features/ui/checkbox/Checkbox';
import {CharacterCounter} from '@app/features/ui/character_counter/CharacterCounter';
import {Form} from '@app/features/ui/components/form/Form';
import {Input, Textarea} from '@app/features/ui/components/form/FormInput';
import {Switch} from '@app/features/ui/components/form/FormSwitch';
import {InlineEdit} from '@app/features/ui/components/InlineEdit';
import {Slider} from '@app/features/ui/components/Slider';
import {SwitchGroup, SwitchGroupCustomItem, SwitchGroupItem} from '@app/features/ui/components/SwitchGroup';
import {RadioGroup} from '@app/features/ui/radio_group/RadioGroup';
import {MagnifyingGlassIcon, PlusIcon, XIcon} from '@phosphor-icons/react';
import {useRemoteFormReset} from '@app/lib/forms/RemoteFormReset';
import {useRef, useState} from 'react';
import {Controller, useForm} from 'react-hook-form';
import {log, scene} from '../scene';

scene('forms/input-shapes', () => (
	<>
		<Input label="Name" placeholder="Ada" defaultValue="A" required maxLength={12} minLength={2} data-flx="own" className="mine" />
		<Input placeholder="Search" leftIcon={<MagnifyingGlassIcon size={16} weight="bold" />} />
		<Input placeholder="  " rightIcon={<XIcon size={16} />} aria-describedby="hint" />
		<Input aria-label="Named" placeholder="Not the name" leftElement={<button type="button">A</button>} leftIcon={<PlusIcon />} rightElement={<button type="button">B</button>} />
		<Input id="own-id" label="Wrong" labelRight={<i>right</i>} error="That is wrong" footer={<p>Footer</p>} aria-describedby="more" value="abc" />
		<Input error="Without a label" footer="Below" value="" onChange={() => {}} />
		<Input type="email" autoComplete="email" label="Mail" disabled value="a@b.c" readOnly={false} />
		<Input type="number" value="1.50" min={0} max={9} step={0.5} onChange={() => {}} error="" />
		<Input autoComplete="new-password" type="password" placeholder="•••" label={<b>Secret</b>} />
	</>
));
scene('forms/input-controlled', () => {
	const [text, setText] = useState('ab');
	const ref = useRef<HTMLInputElement>(null);
	return (
		<>
			<Input id="a" ref={ref} autoFocus value={text} error={text.length > 4 ? 'Too long' : null} onChange={(e) => { log('change', e.target.value); setText(e.target.value.replace(/\d/g, '')); }}
				onFocus={() => log('focus')} onBlur={() => log('blur')} onKeyDown={(e) => log('key', e.key)} label="Letters" />
			<Input id="b" value={text} />
			<Input id="c" type="password" value={text} onChange={(e) => { log('secret', e.target.value); setText(e.target.value); }} label="Secret" />
			<Input id="d" sensitive value={text} onChange={(e) => log('kept', e.target.value)} />
			<Input id="e" autoComplete="one-time-code" value={text} onChange={(e) => setText(e.target.value.toUpperCase())} />
			<button id="f" type="button" onClick={() => { setText('set'); ref.current?.select(); }}>Set</button>
		</>
	);
});
scene('forms/input-render', () => {
	const [text, setText] = useState('');
	return (
		<Input label="Own" value={text} onChange={(e) => setText(e.target.value)} placeholder="P" leftIcon={<PlusIcon />}
			renderInput={({inputProps, inputClassName, ref, defaultInput}) => (text ? <div className={inputClassName}><input {...inputProps} ref={ref} size={4} /></div> : defaultInput)} />
	);
});

scene('forms/textarea-shapes', () => (
	<>
		<Textarea label="About" placeholder="Write" />
		<Textarea label="Long" value={'one\ntwo\nthree\nfour\nfive'} onChange={() => {}} minRows={1} maxRows={3} showCharacterCount maxLength={1000} className="dropped" style={{color: 'red'}} />
		<Textarea label="" placeholder="No label" error="Wrong" footer={<p>Footer</p>} rows={3} id="ta" aria-describedby="more" />
		<Textarea label="Off" disabled value="off" actionButton={<button type="button">Act</button>} showCharacterCount maxLength={5} data-flx="own" />
	</>
));
const Growing = () => {
	const [text, setText] = useState('ab');
	return (
		<>
			<Textarea id="t" label="Grows" value={text} onChange={(e) => { log('change', e.target.value); setText(e.target.value); }} minRows={1} maxRows={4} maxLength={60} showCharacterCount onPaste={() => log('paste')} />
			<Textarea id="u" label="Free" defaultValue="free" onChange={(e) => log('free', e.target.value)} minRows={2} />
			<button id="f" type="button" onClick={() => setText('x\ny\nz')}>Set</button>
		</>
	);
};
scene('forms/textarea-grows', Growing);
scene('forms/textarea-measured', () => {
	useState(() => { CSS.supports = () => false; });
	return <Growing />;
});

scene('forms/counter', () => {
	// As on a server of one's own: no offer of a longer limit.
	useState(() => { DeveloperOptions.selfHostedModeOverride = true; });
	const [n, setN] = useState(40);
	return (
		<>
			<button id="a" type="button" onClick={() => setN(n === 40 ? 60 : n === 60 ? 99 : 1130)}>More</button>
			<CharacterCounter currentLength={n} maxLength={100} canUpgrade={false} premiumMaxLength={0} onUpgradeClick={() => {}} className="mine" />
			<CharacterCounter currentLength={n} maxLength={5000} canUpgrade={true} premiumMaxLength={9000} onUpgradeClick={() => {}} />
			<CharacterCountAnnouncer currentLength={n} maxLength={0} />
		</>
	);
});

scene('forms/switch-shapes', () => (
	<>
		<Switch label="On" value onChange={() => {}} />
		<Switch label="Off" description="What it does" value={false} onChange={() => {}} className="mine" compact />
		<Switch label={<b>Never</b>} description={<i>why</i>} value disabled onChange={() => {}} ariaDescribedBy="more" id="own" />
		<Switch value={false} onChange={() => {}} ariaLabel="Named" label=" " />
		<Switch value={false} disabled onChange={() => {}} ariaLabelledBy="other" ariaLabel="Unused" ariaDescribedBy="more" />
	</>
));
scene('forms/switch-use', () => {
	const [a, setA] = useState(false);
	const [b, setB] = useState(true);
	return (
		<div onClick={() => log('outside')}>
			<Switch id="a" label="First" description="Text" value={a} onChange={(v) => { log('first', v); setA(v); }} />
			<Switch id="b" label="Stays" value={b} onChange={(v) => log('stays', v)} />
			<Switch id="c" label="Never" value={b} disabled onChange={(v) => log('never', v)} />
			<button id="d" type="button" onClick={() => { setA(true); setB(false); }}>Set</button>
		</div>
	);
});
scene('forms/switch-in-form', () => {
	const [a, setA] = useState(false);
	const [b, setB] = useState(true);
	return (
		<form id="form" onClick={(e) => log('click', (e.target as Element).nodeName)} onChange={(e) => log('change', (e.target as HTMLInputElement).checked)} onReset={() => log('reset')}>
			<Switch id="a" label="First" value={a} onChange={(v) => { log('first', v); setA(v); }} />
			<Switch id="b" label="Late" value={b} onChange={(v) => { log('late', v); setTimeout(() => setB(v), 30); }} />
			<Switch id="c" label="Stays" value={false} onChange={(v) => log('stays', v)} />
			<Switch id="e" label="Never" value disabled onChange={(v) => log('never', v)} />
			<button id="d" type="button" onClick={() => setA((a) => !a)}>Turn</button>
			<button id="r" type="reset">Back</button>
		</form>
	);
});

scene('forms/switch-group', () => {
	const [a, setA] = useState(false);
	return (
		<SwitchGroup>
			<SwitchGroupItem label="First" value={a} onChange={(v) => { log('first', v); setA(v); }} shortcut={<kbd>K</kbd>} />
			<SwitchGroupItem label={<b>Off</b>} value disabled onChange={(v) => log('off', v)} />
			<SwitchGroupCustomItem label="Own" value={a} onChange={(v) => { log('own', v); setA(v); }} extraContent={<button id="x" type="button">Extra</button>} />
			<SwitchGroupCustomItem label="Own off" value={!a} disabled onChange={(v) => log('own off', v)} />
		</SwitchGroup>
	);
});

scene('forms/checkbox-shapes', () => (
	<>
		<Checkbox>Plain</Checkbox>
		<Checkbox checked aria-describedby="more" className="mine">Ticked</Checkbox>
		<Checkbox checked type="round" size="small" aria-label="Round" />
		<Checkbox size={30} aria-label="Large" aria-invalid aria-required noFocus />
		<Checkbox checked variant="menu"><b>Menu</b></Checkbox>
		<Checkbox checked variant="menu" disabled>Menu off</Checkbox>
		<Checkbox checked disabled>Off</Checkbox>
		<Checkbox readOnly>Read</Checkbox>
		<Checkbox checked aria-hidden className="mine" />
		<Checkbox disabled variant="menu" type="round" size={15} aria-hidden />
		<Checkbox disabled aria-hidden={true} />
	</>
));
scene('forms/checkbox-use', () => {
	const [a, setA] = useState(false);
	const [b, setB] = useState(true);
	return (
		<div onClick={() => log('outside')}>
			<Checkbox checked={a} onChange={(v) => { log('first', v); setA(v); }} onFocus={() => log('focus')} onBlur={() => log('blur')}>First</Checkbox>
			<Checkbox checked={b} onChange={(v) => log('stays', v)} noFocus onFocus={() => log('never')} onBlur={() => log('blur 2')}>Stays</Checkbox>
			<Checkbox checked={b} readOnly onChange={(v) => log('read', v)} onFocus={() => log('never')}>Read</Checkbox>
			<Checkbox checked={b} disabled onChange={(v) => log('never', v)}>Off</Checkbox>
			<button id="d" type="button" onClick={() => { setA(true); setB(false); }}>Set</button>
		</div>
	);
});
scene('forms/checkbox-in-form', () => {
	const [a, setA] = useState(false);
	return (
		<form onChange={(e) => log('change', (e.target as HTMLInputElement).checked)} onSubmit={(e) => { e.preventDefault(); log('submit'); }}>
			<Checkbox checked={a} onChange={(v) => { log('first', v); setA(v); }}>First</Checkbox>
			<Checkbox checked onChange={(v) => log('stays', v)}>Stays</Checkbox>
			<button id="r" type="reset">Back</button>
		</form>
	);
});

const three = [{value: 'a', name: 'First'}, {value: 'b', name: <b>Second</b>, desc: 'What it is'}, {value: 'c', name: 'Third', desc: <i>why</i>, disabled: true}, {value: 'd', name: 'Fourth'}];
scene('forms/radio-shapes', () => (
	<>
		<RadioGroup options={three} value="b" onChange={() => {}} aria-label="Kinds" className="mine" />
		<RadioGroup options={three} value={null} disabled onChange={() => {}} optionAlign="center" />
		<RadioGroup options={three.slice(0, 2)} value="a" onChange={() => {}} renderContent={(o, checked) => <u>{o.name} {String(checked)}</u>} />
		<RadioGroup options={[]} value={null} onChange={() => {}} />
	</>
));
const Radios = () => {
	const [a, setA] = useState<string | null>(null);
	return (
		<>
			<button id="x" type="button">Before</button>
			<RadioGroup options={three} value={a} onChange={(v) => { log('picked', v); setA(v); }} aria-label="One" />
			<RadioGroup options={three} value="b" onChange={(v) => log('stays', v)} aria-label="Two" />
			<button id="y" type="button" onClick={() => setA('d')}>After</button>
		</>
	);
};
scene('forms/radio-use', () => <div onClick={() => log('outside')}><Radios /></div>);
scene('forms/radio-in-form', () => (
	<form onClick={(e) => log('click', (e.target as Element).nodeName)} onChange={(e) => log('change', (e.target as HTMLInputElement).value)}><Radios /><button id="r" type="reset">Back</button></form>
));

scene('forms/inline-shapes', () => (
	<>
		<InlineEdit value="name" onSave={() => {}} prefix=":" suffix=":" width="100%" className="mine" inputClassName="in" buttonClassName="but" />
		<InlineEdit value="" onSave={() => {}} placeholder="Write" />
		<InlineEdit value=" " onSave={() => {}} width={200} />
	</>
));
scene('forms/inline-use', () => {
	const [text, setText] = useState('name');
	return (
		<>
			<InlineEdit value={text} maxLength={8} prefix=":" suffix=":" getValidationError={(v) => (v.length === 1 ? 'Too short' : null)}
				onSave={async (v) => { log('save', v); await new Promise((r) => setTimeout(r, 40)); setText(v); }} />
			<InlineEdit value={text} allowEmpty onSave={(v) => log('kept', v)} placeholder="Write" />
			<button id="x" type="button">After</button>
		</>
	);
});

interface Person { name: string; code: string; about: string; isOpen: boolean }
scene('forms/form', () => {
	const form = useForm<Person>({defaultValues: {name: 'Ada', code: '', about: '', isOpen: false}});
	const {errors, dirtyFields, isDirty, isSubmitting} = form.formState;
	const submit = async (values: Person) => {
		log('send', JSON.stringify(values));
		await new Promise((r) => setTimeout(r, 40));
		if (values.code === 'bad') form.setError('code', {type: 'server', message: 'Not known'});
	};
	return (
		<>
			<Form form={form} onSubmit={submit} aria-label="Person" id="form" style={{color: 'red'}} onReset={() => log('reset')} onKeyDown={(e) => log('key', e.key)}>
				<Input {...form.register('name', {required: 'Name it', maxLength: {value: 6, message: 'Too long'}, pattern: {value: /^\D*$/, message: 'No digits'}, validate: (v, all) => (v === all.code ? 'Same' : true)})} label="Name" error={errors.name?.message} />
				<Input {...form.register('code', {minLength: {value: 2, message: 'Too short'}})} label="Code" error={errors.code?.message} />
				<Input {...form.register('about')} label="About" error={errors.about?.message} />
				<Controller name="isOpen" control={form.control} render={({field}) => <Switch label="Open" value={field.value} onChange={field.onChange} />} />
			</Form>
			<p>{[form.watch('name'), String(isDirty), Object.keys(dirtyFields).sort().join(), String(isSubmitting)].join(' ')}</p>
			<button id="send" type="button" onClick={() => form.handleSubmit(submit)()}>Send</button>
			<button id="set" type="button" onClick={() => form.setValue('name', 'x1', {shouldDirty: true, shouldValidate: true})}>Set</button>
			<button id="quiet" type="button" onClick={() => form.setValue('code', 'quiet')}>Quiet</button>
			<button id="error" type="button" onClick={() => { form.setError('about', {message: 'Hm'}); form.setError('root', {message: 'All'}); }}>Error</button>
			<button id="clear" type="button" onClick={() => form.clearErrors('about')}>Clear</button>
			<button id="field" type="button" onClick={() => form.resetField('name', {keepError: true})}>Field</button>
			<button id="to" type="button" onClick={() => form.reset({name: 'New', code: '1', about: 'b', isOpen: true})}>To</button>
			<button id="back" type="button" onClick={() => form.reset()}>Back</button>
		</>
	);
});
scene('forms/form-remote', () => {
	const [remote, setRemote] = useState<{id: string; name: string} | null>(null);
	const form = useForm<{name: string}>({defaultValues: {name: ''}});
	const {resetToRemoteValues, commitRemoteValues} = useRemoteFormReset({form, identityKey: remote?.id, remoteValues: remote, getFormValues: (r) => ({name: r.name}), onApply: (r, why) => log('apply', r.name, why)});
	return (
		<>
			<Input {...form.register('name')} label="Name" />
			<p>{String(form.formState.isDirty)}</p>
			<button id="a" type="button" onClick={() => setRemote({id: '1', name: 'one'})}>One</button>
			<button id="b" type="button" onClick={() => setRemote({id: '1', name: 'other'})}>Other</button>
			<button id="c" type="button" onClick={() => setRemote({id: '2', name: 'two'})}>Two</button>
			<button id="d" type="button" onClick={resetToRemoteValues}>Back</button>
			<button id="e" type="button" onClick={() => commitRemoteValues({id: '2', name: form.getValues('name')})}>Keep</button>
		</>
	);
});
scene('forms/form-textarea', () => {
	const form = useForm<{text: string}>({defaultValues: {text: 'one'}});
	return (
		<Form form={form} onSubmit={(v) => log('send', v.text)}>
			<Textarea {...form.register('text', {required: true})} label="Text" error={form.formState.errors.text?.message} />
			<button id="set" type="button" onClick={() => form.setValue('text', 'a\nb', {shouldDirty: true})}>Set</button>
			<button id="send" type="submit">Send</button>
		</Form>
	);
});

const wide = {width: 400, margin: '20px 0'};
scene('forms/slider-shapes', () => (
	<div style={wide}>
		<Slider defaultValue={10} factoryDefaultValue={50} className="mine" ariaLabel="Named" ariaValueText="ten" />
		<Slider defaultValue={30} factoryDefaultValue={50} disabled mini ariaLabelledBy="other" barStyles={{backgroundColor: 'red', height: 9}} fillStyles={{backgroundColor: 'blue'}}><i>in</i></Slider>
		<Slider defaultValue={50} factoryDefaultValue={50} minValue={-20} maxValue={120} step={5} showResetButton markers={[0, 50, 100]} value={33} />
		<Slider defaultValue={2} factoryDefaultValue={2} markers={[8, 1, 2, 4]} equidistant stickToMarkers markerPosition="below" value={3.2} showResetButton resetTooltip="Back" onMarkerRender={(m) => (m === 4 ? null : <b>{m}x</b>)} />
		<Slider defaultValue={1.5} factoryDefaultValue={1} minValue={0.5} maxValue={3} step={0.1} showResetButton resetButtonPlacement="below" resetLabel="Go back" resetAccessory={<u>more</u>} />
		<Slider defaultValue={1} factoryDefaultValue={1} minValue={1} maxValue={1} showResetButton resetButtonPlacement="below" />
		<Slider defaultValue={1} factoryDefaultValue={1} markers={[5]} />
		<div style={{height: 120}}><Slider defaultValue={30} factoryDefaultValue={1} orientation="vertical" /></div>
	</div>
));
scene('forms/slider-tooltip', () => (
	<div style={{...wide, paddingTop: 60}}>
		<Slider defaultValue={0} factoryDefaultValue={0} step={1} onValueRender={(v) => <b>{v} and more words</b>} />
		<Slider defaultValue={50} factoryDefaultValue={0} step={1} onValueRender={(v) => `${v}%`} />
		<Slider defaultValue={1} factoryDefaultValue={2} markers={[1, 2, 5]} stickToMarkers onValueRender={(v) => v} />
		<div style={{position: 'fixed', top: 0, left: 300, width: 200}}><Slider defaultValue={50} factoryDefaultValue={0} step={1} onValueRender={(v) => `high ${v}`} /></div>
	</div>
));
scene('forms/slider-use', () => {
	const [a, setA] = useState(20);
	useState(() => { for (const kind of ['slider-drag-start', 'slider-drag-end']) document.addEventListener(kind, () => log(kind)); });
	return (
		<div style={wide} onClick={() => log('outside')} onPointerDown={() => log('down')} onKeyDown={(e) => log('key', e.key)}>
			<Slider defaultValue={20} factoryDefaultValue={40} value={a} step={1} onValueChange={(v) => { log('a', v); setA(v); }} showResetButton onPointerInteractionChange={(v) => log('held', v)} />
			<Slider defaultValue={1} factoryDefaultValue={2} markers={[1, 2, 4, 8]} equidistant step={0.1} asValueChanges={(v) => log('as', v)} onValueChange={(v) => log('b', v)} stopEventPropagation showResetButton />
			<Slider defaultValue={1} factoryDefaultValue={2} markers={[1, 2, 5]} stickToMarkers onValueChange={(v) => log('c', v)} />
			<Slider defaultValue={a} factoryDefaultValue={2} minValue={0} maxValue={50} step={0.5} onValueChange={(v) => log('d', v)} onReset={() => log('reset')} showResetButton resetButtonPlacement="below" />
			<Slider defaultValue={a} factoryDefaultValue={2} disabled={a > 50} onValueChange={(v) => log('e', v)} />
			<div style={{height: 120}}><Slider defaultValue={30} factoryDefaultValue={1} orientation="vertical" onValueChange={(v) => log('f', v)} /></div>
		</div>
	);
});
