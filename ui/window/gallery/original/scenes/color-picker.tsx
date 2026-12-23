// SPDX-License-Identifier: AGPL-3.0-or-later
import {ColorPickerPopover} from '@app/features/app/components/floating/ColorPickerPopover';
import {ColorPickerField} from '@app/features/ui/components/form/ColorPickerField';
import {useState} from 'react';
import {log, scene} from '../scene';

const none = () => {};
const Other = () => <button id="other" type="button">Other</button>;
/** A field that keeps the colour it is given and says so. */
const Kept = ({start = 0x3366cc, ...rest}: any) => {
	const [value, setValue] = useState(start);
	return <ColorPickerField value={value} onChange={(v: number) => { log('change', v); setValue(v); }} {...rest} />;
};
const Picker = ({start = '#3366CC', ...rest}: any) => {
	const [color, setColor] = useState(start);
	return <ColorPickerPopover color={color} onChange={(c) => { log('change', c); setColor(c); }} onReset={() => { log('reset'); setColor('#4641D9'); }} {...rest} />;
};

scene('color-picker/states', () => (
	<div style={{width: 320, display: 'flex', flexDirection: 'column', gap: 8}}>
		<ColorPickerField label="Colour" description="Of the name" value={0x3366cc} onChange={none} />
		<ColorPickerField label="Off" value={0xffcc00} onChange={none} disabled />
		<ColorPickerField value={0} onChange={none} className="mine" descriptionClassName="theirs" />
		<ColorPickerField value={0} defaultValue={0x99aab5} isDefaultValue onChange={none} description="" />
		<ColorPickerField value={0} defaultValue={0x99aab5} onChange={none} />
		<ColorPickerField value={0xffffff} onChange={none} />
	</div>
));
scene('color-picker/typing', () => <div style={{width: 320}}><Kept label="Colour" /><Other /></div>);
scene('color-picker/open', () => <div style={{width: 320}}><Kept label="Colour" /><Other /></div>);
scene('color-picker/pressing', () => <div style={{width: 320}}><Kept label="Colour" /><Other /></div>);
scene('color-picker/closing', () => <div style={{width: 320}}><Kept label="Colour" /><Other /></div>);
scene('color-picker/keys', () => <div style={{width: 320}}><Kept label="Colour" /><Other /></div>);
scene('color-picker/drag', () => <div style={{width: 320}}><Kept label="Colour" /></div>);
scene('color-picker/reset', () => <div style={{width: 320}}><Kept label="Colour" /></div>);
scene('color-picker/reset to default', () => {
	const [value, setValue] = useState(0x3366cc);
	return (
		<div style={{width: 320}}>
			<ColorPickerField value={value} defaultValue={0x99aab5} isDefaultValue={value === 0} onReset={() => { log('reset'); setValue(0); }} onChange={(v) => { log('change', v); setValue(v); }} />
		</div>
	);
});
scene('color-picker/bottom', () => <div style={{position: 'fixed', top: 520, left: 100, width: 320}}><Kept /></div>);
scene('color-picker/right edge', () => <div style={{position: 'fixed', top: 20, right: 0, width: 120}}><Kept /></div>);
scene('color-picker/no room', () => <div style={{position: 'fixed', top: 240, left: 100, width: 320}}><Kept /></div>);
scene('color-picker/disabled', () => <div style={{width: 320}}><Kept label="Colour" disabled /><Other /></div>);
scene('color-picker/refuses', () => <div style={{width: 320}}><ColorPickerField value={0x3366cc} onChange={(v) => log('change', v)} /><Other /></div>);
scene('color-picker/changes', () => {
	const [value, setValue] = useState(0x3366cc);
	return <div style={{width: 320}}><ColorPickerField value={value} onChange={none} /><button id="other" type="button" onClick={() => setValue((v) => v + 0x2200)}>Other</button></div>;
});
scene('color-picker/popover', () => <Picker />);
scene('color-picker/popover alpha', () => <Picker showAlpha start="#3366CC80"><b>Between</b></Picker>);
scene('color-picker/popover plain', () => <Picker start="#4641D9" />);
scene('color-picker/popover odd', () => <Picker start="not a colour" />);
scene('color-picker/popover alpha keys', () => <Picker showAlpha start="#3366CC80" />);
scene('color-picker/names', () => (
	<div style={{display: 'flex', flexWrap: 'wrap'}}>
		{['#FF0000', '#FF8000', '#FFFF00', '#00FF00', '#00FFFF', '#0000FF', '#8000FF', '#FF00FF', '#FFFFFF', '#000000', '#808080', '#5C4033', '#FFC0CB', '#808000', '#203040', '#ff0080'].map((c) => <ColorPickerPopover key={c} color={c} onChange={none} onReset={none} />)}
	</div>
));
