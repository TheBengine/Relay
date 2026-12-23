// SPDX-License-Identifier: AGPL-3.0-or-later
const paste = (text) => async (p) => { await p.evaluate((t) => navigator.clipboard.writeText(t), text); await p.keyboard.press('Control+V'); };
const grows = ['click #t', 'press End', 'type  cd', 'press Enter', 'type 😀 e', 'press Enter', 'press Enter', 'press Enter', 'type last', 'wait 450',
	paste('a\tb'), paste('plain'), 'press Control+Z', 'click #f', 'wait 450', 'click #u', 'type more', 'press Enter', 'press Enter', 'press Enter', (p) => p.setViewportSize({width: 500, height: 640}), (p) => p.setViewportSize({width: 900, height: 640})];
const switches = ['click #a', 'press Space', 'press Enter', 'press Tab', 'press Space', 'click label >> nth=0', 'click #b', 'wait 60', (p) => p.click('#c', {force: true}), 'click #d', 'wait 60'];
const radios = ['click #x', 'press Tab', 'press ArrowDown', 'press ArrowDown', 'press ArrowDown', 'press ArrowUp', 'press Enter', 'press End', 'press Home', 'press Space', 'press ArrowLeft', 'press Tab', 'press ArrowDown', 'press Space', 'press Shift+Tab', 'press Shift+Tab', 'press Tab',
	'click [role=radio] >> nth=1', 'click [role=radio] >> nth=1', 'click [role=radio] >> nth=7', 'click #y', 'press Shift+Tab', 'press Shift+Tab'];
export default {
	'forms/input-shapes': ['click label >> nth=0', 'type bcd', 'click #own-id', 'type x', 'click label >> nth=-1', 'type pw', 'hover button >> nth=-1', 'click button >> nth=-1', 'type x', 'click button >> nth=-1'],
	'forms/input-controlled': ['type c1d', 'press Home', 'type 2z', 'press Tab', 'type q', 'press Tab', 'type 9', 'click button >> nth=0', 'type 8', 'press Tab', 'type 7', 'press Tab', 'type u', 'click #f', 'type n'],
	'forms/input-render': ['click input', 'type a', 'press Tab', 'click input', 'press Backspace', 'press Backspace'],
	'forms/textarea-shapes': ['click label >> nth=0', 'type a', 'press Enter', 'type b', 'press Enter', 'type c', 'press Tab'],
	'forms/textarea-grows': grows,
	'forms/textarea-measured': grows,
	// Each step ends after the 400 ms that the announcement waits, else it is chance what is said already.
	'forms/counter': Array(3).fill(async (p) => { await p.click('#a'); await p.waitForTimeout(500); }),
	'forms/form': ['click label >> nth=0', 'press Control+A', 'press Backspace', 'press Tab', 'type b', 'press Enter', 'wait 60', 'type long er', 'press Tab', 'type b', 'press Tab', 'type c', 'press Enter', 'type d', 'press Tab', 'press Space', 'click #send', 'wait 60', 'click label >> nth=1', 'press Control+A', 'type bad', 'press Enter', 'wait 60', 'type x',
		'click #set', 'click #quiet', 'click #error', 'click #clear', 'click #send', 'wait 60', 'click #field', 'click #to', 'click label >> nth=0', 'press End', 'type 1', 'press Backspace', 'click #error', 'click #back', 'click label >> nth=0', 'type x', 'press Enter', 'click #to', 'wait 60', 'type y'],
	'forms/form-textarea': ['click label', 'type a', 'click #set', 'click #send', 'click label', 'press Control+A', 'press Backspace', 'click #send', 'wait 30', 'type z', 'press Enter', 'click #send'],
	'forms/form-remote': ['click #a', 'click #b', 'click label', 'press End', 'type s', 'click #a', 'click #c', 'click label', 'press End', 'type s', 'click #a', 'click #c', 'click label', 'type z', 'click #d', 'click label', 'type z', 'click #e'],
	'forms/switch-group': ['click button >> nth=0', 'click [role=switch] >> nth=0', 'press Tab', 'press Tab', 'press Space', (p) => p.click('button:disabled >> nth=0', {force: true}), 'click [role=switch] >> nth=2'],
	'forms/checkbox-shapes': ['hover label >> nth=0', 'click label >> nth=0', 'press Tab'],
	'forms/checkbox-use': ['click label >> nth=0', 'press Space', 'press Enter', 'click [role=checkbox] >> nth=0', 'press Tab', 'press Space', 'press Tab', 'press Space', 'press Tab', 'click label >> nth=2', (p) => p.click('label >> nth=3', {force: true}), 'click #d'],
	'forms/checkbox-in-form': ['click label >> nth=0', 'press Enter', 'press Space', 'click label >> nth=1', 'click label >> nth=0', 'click #r'],
	'forms/radio-shapes': ['hover [role=radio] >> nth=0', 'click [role=radio] >> nth=0'],
	'forms/radio-use': radios,
	'forms/radio-in-form': [...radios, 'click #r'],
	'forms/inline-use': ['hover button >> nth=0', 'click button >> nth=0', 'type longer than', 'press Enter', 'wait 80', 'click button >> nth=0', 'press Control+A', 'type x', 'press Enter', 'type y', 'press Escape', 'wait 80',
		'click button >> nth=0', 'press Control+A', 'press Backspace', 'click #x', 'wait 80', 'click button >> nth=0', 'press Enter', 'click button >> nth=1', 'press Control+A', 'press Backspace', 'press Tab', 'wait 80', 'click button >> nth=1', 'press Escape'],
	'forms/switch-shapes': ['hover label >> nth=0', 'click label >> nth=1'],
	'forms/switch-use': switches,
	'forms/switch-in-form': [...switches, 'click #a', 'click #r', 'wait 60', 'press Tab', 'press Enter'],
};
