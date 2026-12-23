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
/** Does a step, waits, and takes off the styles that framer-motion leaves on what has moved. */
const still = (step) => async (p) => {
	const [what, ...rest] = step.split(' ');
	if (what === 'click') await p.click(rest.join(' ')); else if (what === 'press') await p.keyboard.press(rest[0]);
	await p.waitForTimeout(1300);
	await p.evaluate(() => document.querySelectorAll('[data-flx$=".content-wrapper"], [data-flx="ui.stepped-carousel.container"], [data-flx="own"], [data-flx="ui.stepped-carousel.pane"]').forEach((e) => {
		for (const name of ['height', 'opacity', 'transform']) e.style.removeProperty(name);
		if (!e.getAttribute('style')) e.removeAttribute('style');
	}));
};
const caret = (n) => `click [data-flx="ui.accordion.accordion.caret-button.toggle.button"] >> nth=${n}`;
/** Opens another accordion and writes down how far its title strays meanwhile, and where the list is scrolled to in the end. */
const anchored = (id) => async (p) => {
	await p.evaluate(async (id) => {
		const title = document.querySelector(`#${id} button`), box = document.querySelector('#box'), top = title.getBoundingClientRect().top;
		title.click();
		let far = 0;
		for (const end = performance.now() + 1300; performance.now() < end;) {
			await new Promise(requestAnimationFrame);
			await new Promise((done) => setTimeout(done));
			far = Math.max(far, Math.abs(title.getBoundingClientRect().top - top));
		}
		const row = document.createElement('p');
		row.textContent = `${id} strays ${far > 40 ? 'far' : 'little'}, scrolled ${Math.round(box.scrollTop)}`;
		document.body.append(row);
	}, id);
	await still('wait')(p);
};
/** Presses a step's button and writes down to which sides the panes slide. */
const slides = (id) => async (p) => {
	await p.evaluate(async (id) => {
		const seen = [];
		document.querySelector(`#${id}`).click();
		for (const end = performance.now() + 600; performance.now() < end;) {
			await new Promise(requestAnimationFrame);
			const pane = document.querySelector('[data-flx="ui.stepped-carousel.pane"]');
			const x = pane ? new DOMMatrix(getComputedStyle(pane).transform).m41 : 0, side = `${pane?.textContent.slice(0, 7)} ${x > 3 ? 'right' : x < -3 ? 'left' : ''}`;
			if (Math.abs(x) > 3 && seen.at(-1) !== side) seen.push(side);
		}
		const row = document.createElement('p');
		row.textContent = seen.join(', ');
		document.body.append(row);
	}, id);
	await still('wait')(p);
};
export default {
	'controls/accordion-anchor': ['b', 'c', 'a', 'b', 'b'].map(anchored),
	'controls/floating-pane-ring': ['press Tab', 'press ArrowRight', 'wait 100', 'press ArrowRight', 'wait 100'],
	'controls/resizable-pane-popout': ['bottom-start', 'right-end', 'bottom'].flatMap((id) => [`click #${id}`, 'wait 400', async (p) => { await p.keyboard.press('Escape'); await p.waitForTimeout(400); }]),
	'controls/focus-ring-wrapper': ['click #a', 'click #b', 'click #c'],
	'controls/copy-button': [press(0), clipboard, 'wait 2300', press(1), clipboard],
	'controls/pagination': ['click button >> nth=2', 'click button:text-is("20") >> nth=0', 'click button:text-is("20") >> nth=1', 'click button:text-is("1") >> nth=1', 'click button:text-is("4") >> nth=0',
		'click button:text-is("…") >> nth=0', 'type 7', 'press Enter', 'click button:text-is("…") >> nth=0', 'type 900', 'press Enter', 'click button:text-is("…") >> nth=1', 'type 0', 'press Enter', 'click button:text-is("…") >> nth=0', 'type 1.9', 'press Tab'],
	'controls/tabs': tabs,
	'controls/segmented-tabs': [...tabs.filter((step) => !step.startsWith('wait')), 'click [role=radio] >> nth=2', 'press ArrowRight', 'press ArrowUp', 'press Tab', 'press ArrowRight'].map(settle),
	'controls/warning-alert': ['click text=Read more'],
	'controls/emoji-tooltip': ['click button', 'press Enter', 'click text=Only this'],
	'controls/accordion': ['click button', caret(0), 'click text=Full', 'click #act', 'click text=With words', 'click text=Compact', 'press Enter', caret(2), caret(3), 'click text=Plain'].map(still),
	'controls/stepped-carousel': ['click button', 'click #second', 'click text=More', 'click #third', 'click #first', 'click #third'].map(still).concat(['first', 'third', 'first', 'second', 'first'].map(slides)),
	'controls/floating-pane': ['mouse 60 21', 'down', 'up', (p) => p.dblclick('button >> nth=0'), 'press a', 'press ArrowLeft', (p) => p.dblclick('[data-floating-pane-resize-edge=right] >> nth=1')],
	'controls/resizable-pane': [(p) => p.click('[data-resizable-pane-edge=top]'), 'press ArrowUp', 'press Tab', 'press Home', async (p) => {
		const box = await p.locator('[role=separator]').boundingBox();
		await p.mouse.move(box.x + box.width / 2, box.y + 50);
	}, 'down', 'mouse 650 200', 'mouse 500 200', 'mouse 880 200', 'up', 'mouse 700 200'],
	'controls/relay-blocks': ['click button', clipboard],
	'controls/relay-fields': ['type b', 'wait 100', 'type cdefgh', 'press Enter', 'click label:has-text("Password")', 'type pw', 'press Enter', 'press Tab', 'click [role=radio] >> nth=0', 'click label:has-text("Fine")', 'click #other', 'wait 100',
		'click [data-flx="relay.slider.gain.reset"]', 'click #other', 'click #other'],
	'controls/helpers': ['click #queue', 'wait 200', 'click #begin', 'click #begin', 'click #release', 'click #begin', 'wait 2100', 'click #begin', 'click #copy', clipboard],
};
