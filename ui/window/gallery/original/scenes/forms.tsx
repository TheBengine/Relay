// SPDX-License-Identifier: AGPL-3.0-or-later
import DeveloperOptions from '@app/features/devtools/state/DeveloperOptions';
import {CharacterCountAnnouncer} from '@app/features/ui/character_counter/CharacterCountAnnouncer';
import {CharacterCounter} from '@app/features/ui/character_counter/CharacterCounter';
import {Input, Textarea} from '@app/features/ui/components/form/FormInput';
import {Switch} from '@app/features/ui/components/form/FormSwitch';
import {MagnifyingGlassIcon, PlusIcon, XIcon} from '@phosphor-icons/react';
import {useRef, useState} from 'react';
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
			<CharacterCounter currentLength={n} maxLength={100} canUpgrade={false} premiumMaxLength={0} onUpgradeClick={() => {}} className="mine" />
			<CharacterCounter currentLength={n} maxLength={5000} canUpgrade={true} premiumMaxLength={9000} onUpgradeClick={() => {}} />
			<CharacterCountAnnouncer currentLength={n} maxLength={0} />
			<button id="a" type="button" onClick={() => setN(n === 40 ? 60 : n === 60 ? 99 : 1130)}>More</button>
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
