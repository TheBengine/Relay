// SPDX-License-Identifier: AGPL-3.0-or-later
const paste = (text) => async (p) => { await p.evaluate((t) => navigator.clipboard.writeText(t), text); await p.keyboard.press('Control+V'); };
const grows = ['click #t', 'press End', 'type  cd', 'press Enter', 'type 😀 e', 'press Enter', 'press Enter', 'press Enter', 'type last', 'wait 450',
	paste('a\tb'), paste('plain'), 'press Control+Z', 'click #f', 'wait 450', 'click #u', 'type more', 'press Enter', 'press Enter', 'press Enter', (p) => p.setViewportSize({width: 500, height: 640}), (p) => p.setViewportSize({width: 900, height: 640})];
const switches = ['click #a', 'press Space', 'press Enter', 'press Tab', 'press Space', 'click label >> nth=0', 'click #b', 'wait 60', (p) => p.click('#c', {force: true}), 'click #d', 'wait 60'];
/** Radix picks after an arrow key only while the key is still down a moment later; a press without length is a matter of luck. */
const hold = (steps) => steps.map((step) => /^press Arrow/.test(step) ? (p) => p.keyboard.press(step.slice(6), {delay: 50}) : step);
const radios = hold(['click #x', 'press Tab', 'press ArrowDown', 'press ArrowDown', 'press ArrowDown', 'press ArrowUp', 'press Enter', 'press End', 'press Home', 'press Space', 'press ArrowLeft', 'press Tab', 'press ArrowDown', 'press Space', 'press Shift+Tab', 'press Shift+Tab', 'press Tab',
	'click [role=radio] >> nth=1', 'click [role=radio] >> nth=1', 'click [role=radio] >> nth=7', 'click #y', 'press Shift+Tab', 'press Shift+Tab']);
/** Presses the nth slider's track at a part of its length, or drags its thumb there. */
const track = (n, to, thumb, vertical) => async (p) => {
	const at = p.locator('[data-flx="ui.slider.base-slider.control.pointer-down"]').nth(n), box = await at.boundingBox();
	const x = vertical ? box.x + box.width / 2 : box.x + box.width * to, y = vertical ? box.y + box.height * (1 - to) : box.y + box.height / 2;
	if (thumb) { const t = await at.locator('[data-slider-thumb]').boundingBox(); await p.mouse.move(t.x + t.width / 2 + 2, t.y + t.height / 2); } else await p.mouse.move(x, y);
	await p.mouse.down();
	if (thumb) await p.mouse.move(x, y, {steps: 5});
};
/** The thumb grows under the pointer and the tooltip follows it. */
const thumb = (n) => async (p) => { await p.hover(`[data-slider-thumb] >> nth=${n}`); await p.waitForTimeout(400); };
export default {
	'forms/slider-tooltip': [thumb(0), 'mouse 600 600', 'wait 100', async (p) => { await track(0, 0.5)(p); await p.waitForTimeout(400); }, async (p) => { await p.mouse.move(850, 200); await p.waitForTimeout(400); }, 'up', 'wait 100',
		...['ArrowLeft', 'ArrowLeft', 'Tab', 'End'].map((key) => async (p) => { await p.keyboard.press(key); await p.waitForTimeout(400); }), thumb(2), 'press Tab', 'press ArrowRight', 'wait 100', thumb(3), 'mouse 600 600', 'wait 100'],
	'forms/slider-use': [track(0, 0.7), 'mouse 300 50', 'mouse 100 60', 'up', 'press ArrowRight', 'press Shift+ArrowUp', 'press ArrowLeft', 'press PageDown', 'press PageUp', 'press Home', 'press ArrowDown', 'press End', 'press x', 'press Tab', 'press Space',
		'click button >> nth=0', track(0, 0.3, true), 'up', track(1, 0.6), 'up', 'press ArrowRight', track(1, 0.9, true), 'up', 'click button >> nth=1', track(2, 0.5), 'up', 'press ArrowRight', 'press Shift+ArrowRight', track(3, 0.33), 'up', 'click button >> nth=2',
		track(4, 0.2), 'up', track(0, 0.9), 'up', track(4, 0.4), 'up', track(5, 0.8, false, true), 'up', track(5, 0.1, true, true), 'up', 'press ArrowUp', 'press Tab', 'press Shift+Tab', 'press ArrowRight', 'click button >> nth=2'],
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
	'forms/radio-in-form': hold([...radios, 'click #r']),
	'forms/inline-use': ['hover button >> nth=0', 'click button >> nth=0', 'type longer than', 'press Enter', 'wait 80', 'click button >> nth=0', 'press Control+A', 'type x', 'press Enter', 'type y', 'press Escape', 'wait 80',
		'click button >> nth=0', 'press Control+A', 'press Backspace', 'click #x', 'wait 80', 'click button >> nth=0', 'press Enter', 'click button >> nth=1', 'press Control+A', 'press Backspace', 'press Tab', 'wait 80', 'click button >> nth=1', 'press Escape'],
	'forms/switch-shapes': ['hover label >> nth=0', 'click label >> nth=1'],
	'forms/switch-use': switches,
	'forms/switch-in-form': [...switches, 'click #a', 'click #r', 'wait 60', 'press Tab', 'press Enter'],
};
