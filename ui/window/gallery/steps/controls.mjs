// SPDX-License-Identifier: AGPL-3.0-or-later
const clipboard = (p) => p.evaluate(async () => { const row = document.createElement('p'); row.textContent = await navigator.clipboard.readText(); document.body.append(row); });
/** The copy button takes no pointer until what surrounds it is hovered. */
const press = (n) => (p) => p.evaluate((n) => document.querySelectorAll('button')[n].click(), n);
const tabs = ['click [role=tab] >> nth=1', 'wait 700', 'press ArrowRight', 'press ArrowRight', 'press ArrowLeft', 'press Home', 'press End', 'press ArrowUp', 'press ArrowDown', 'wait 700', 'press Tab', 'press ArrowRight', 'press ArrowLeft', 'press Space', 'press Enter', 'press Shift+Tab', 'wait 700'];
/** Does a step, waits for the background to arrive and removes the transform that framer-motion leaves on it. */
const settle = (step) => async (p) => {
	const [what, ...rest] = step.split(' ');
	if (what === 'click') await p.click(rest.join(' ')); else await p.keyboard.press(rest[0]);
	await p.waitForTimeout(700);
	await p.evaluate(() => document.querySelectorAll('[data-flx$=".tab-background"]').forEach((e) => { e.style.removeProperty('transform'); e.style.removeProperty('transform-origin'); }));
};
export default {
	'controls/focus-ring-wrapper': ['click #a', 'click #b', 'click #c'],
	'controls/copy-button': [press(0), clipboard, 'wait 2300', press(1), clipboard],
	'controls/pagination': ['click button >> nth=2', 'click button:text-is("20") >> nth=0', 'click button:text-is("20") >> nth=1', 'click button:text-is("1") >> nth=1', 'click button:text-is("4") >> nth=0',
		'click button:text-is("…") >> nth=0', 'type 7', 'press Enter', 'click button:text-is("…") >> nth=0', 'type 900', 'press Enter', 'click button:text-is("…") >> nth=1', 'type 0', 'press Enter', 'click button:text-is("…") >> nth=0', 'type 1.9', 'press Tab'],
	'controls/tabs': tabs,
	'controls/segmented-tabs': [...tabs.filter((step) => !step.startsWith('wait')), 'click [role=radio] >> nth=2', 'press ArrowRight', 'press ArrowUp', 'press Tab', 'press ArrowRight'].map(settle),
	'controls/warning-alert': ['click text=Read more'],
	'controls/emoji-tooltip': ['click button', 'press Enter', 'click text=Only this'],
};
