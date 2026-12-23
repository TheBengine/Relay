// SPDX-License-Identifier: AGPL-3.0-or-later
const paste = (text) => async (p) => { await p.evaluate((t) => navigator.clipboard.writeText(t), text); await p.keyboard.press('Control+V'); };
const grows = ['click #t', 'press End', 'type  cd', 'press Enter', 'type 😀 e', 'press Enter', 'press Enter', 'press Enter', 'type last', 'wait 450',
	paste('a\tb'), paste('plain'), 'press Control+Z', 'click #f', 'wait 450', 'click #u', 'type more', 'press Enter', 'press Enter', 'press Enter', (p) => p.setViewportSize({width: 500, height: 640}), (p) => p.setViewportSize({width: 900, height: 640})];
const switches = ['click #a', 'press Space', 'press Enter', 'press Tab', 'press Space', 'click label >> nth=0', 'click #b', 'wait 60', (p) => p.click('#c', {force: true}), 'click #d', 'wait 60'];
export default {
	'forms/input-shapes': ['click label >> nth=0', 'type bcd', 'click #own-id', 'type x', 'click label >> nth=-1', 'type pw', 'hover button >> nth=-1', 'click button >> nth=-1', 'type x', 'click button >> nth=-1'],
	'forms/input-controlled': ['type c1d', 'press Home', 'type 2z', 'press Tab', 'type q', 'press Tab', 'type 9', 'click button >> nth=0', 'type 8', 'press Tab', 'type 7', 'press Tab', 'type u', 'click #f', 'type n'],
	'forms/input-render': ['click input', 'type a', 'press Tab', 'click input', 'press Backspace', 'press Backspace'],
	'forms/textarea-shapes': ['click label >> nth=0', 'type a', 'press Enter', 'type b', 'press Enter', 'type c', 'press Tab'],
	'forms/textarea-grows': grows,
	'forms/textarea-measured': grows,
	'forms/counter': ['click #a', 'wait 450', 'click #a', 'wait 450', 'click #a', 'wait 450', 'hover span >> nth=0'],
	'forms/switch-shapes': ['hover label >> nth=0', 'click label >> nth=1'],
	'forms/switch-use': switches,
	'forms/switch-in-form': [...switches, 'click #a', 'click #r', 'wait 60', 'press Tab', 'press Enter'],
};
