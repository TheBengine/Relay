// SPDX-License-Identifier: AGPL-3.0-or-later
const row = (name) => `#row-${name}`, line = (text) => `[role="menuitem"]:has-text("${text}")`;
const bar = (name, label) => `${row(name)} button[aria-label="${label}"]`;
const select = (name) => (p) => p.evaluate((name) => { const text = document.querySelector(`#row-${name} p`).firstChild; getSelection().setBaseAndExtent(text, 0, text, 8); }, name);
const shiftClick = (css) => (p) => p.click(css, {modifiers: ['Shift']});
/** A click beside the selected text would take the selection away. */
const rightAtStart = (name) => (p) => p.click(`#row-${name} p`, {button: 'right', position: {x: 20, y: 10}});
/** Its menu may open between the look at the elements and the picture. */
const openSubmenu = async (p) => { await p.hover(line('Add reaction')); await p.waitForTimeout(400); };
const copied = (p) => p.evaluate(async () => { document.querySelector('main').dataset.copied = await navigator.clipboard.readText(); });
/** First only the pointer comes: where it presses at once, the original's hints are between two renders. */
const press = (css) => [`hover ${css}`, `click ${css}`];
const place = (name) => `[role="dialog"] button[aria-pressed]:has-text("${name}")`, search = '[role="dialog"] input[type="text"]', send = '[role="dialog"] button:has-text("Send (")';
/** The scroll bar was measured while the window still grew. */
const open = (name) => async (p) => { await p.click(`#forward-${name}`); await p.waitForTimeout(400); for (const width of ['1px', '']) { await p.evaluate((width) => { for (const thumb of document.querySelectorAll('[role="dialog"] [data-scroller-thumb]')) { const track = thumb.parentElement; track.style.width = width; track.getAttribute('style') || track.removeAttribute('style'); } }, width); await p.waitForTimeout(100); } };
/** Otherwise what is left to wait says another second on the other side. */
const stopClock = (p) => p.evaluate(() => { const now = Date.now(); window.goOn = Date.now; Date.now = () => now; });
const goOn = (p) => p.evaluate(() => { Date.now = window.goOn; });
const say = (text) => async (p) => { await p.click('[role="dialog"] [contenteditable="true"]'); await p.keyboard.type(text); };
export default {
	'actions/bar-shift': ['down', 'up', (p) => p.keyboard.down('Shift'), `hover ${bar('own', 'Pin message')}`, 'wait 300', (p) => p.keyboard.up('Shift')],
	'actions/bar-hover': [`hover ${row('own')} button >> nth=0`, 'wait 400', `hover ${bar('own', 'Edit message')}`, 'wait 400', `hover ${bar('other', 'Reply')}`, 'wait 400', 'mouse 890 630'],
	'actions/bar-keys': [`focus ${row('other')}`, 'press Tab', 'press Tab', 'press Tab', 'press Tab', 'press Tab', 'press Tab', 'press Tab', 'press Enter', 'press ArrowDown', 'press ArrowDown', 'press Escape', 'press Shift+Tab', 'press Enter'],
	'actions/bar-more': [...press(bar('other', 'More')), 'press Escape', ...press(bar('own', 'More')), (p) => p.keyboard.down('Shift'), (p) => p.keyboard.up('Shift')],
	'actions/bar-only-more': [...press(bar('other', 'More')), 'press Escape'],
	'actions/bar-picker': [...press(bar('other', 'Add reaction')), 'mouse 300 600', 'press Escape', ...press(bar('other', 'More')), `click ${line('Add reaction')}`, 'mouse 300 600', 'press Escape'],
	'actions/bar-commands': [...press(bar('own', 'Edit message')), ...press(bar('other', 'Reply')), `hover ${bar('other', 'Reply')}`, shiftClick(bar('other', 'Reply')), ...press(bar('own', 'Create thread')), ...press(`${row('other')} button >> nth=0`), 'wait 300'],
	'actions/menu-own': [`right ${row('own')} p`, openSubmenu, 'press ArrowRight', 'press ArrowLeft', 'press ArrowDown', 'press Escape'],
	'actions/menu-other': [`right ${row('other')} p`, 'press ArrowDown', 'press ArrowDown', 'press End', 'press Home', 'press Escape'],
	'actions/menu-quiet': [`right ${row('quiet')} p`, 'press Escape', `right ${row('group')} p`, 'press Escape'],
	'actions/menu-files': [`right ${row('files')}`, 'press Escape', `right ${row('link')} p`, 'press Escape', `right ${row('link')} p`, `click ${line('Copy link')}`, copied],
	'actions/menu-unsent': [`right ${row('failed')} p`, 'press Escape', `right ${row('sending')} p`, 'press Escape'],
	'actions/menu-shortcuts': [`right ${row('other')} p`, 'press Escape', `right ${row('own')} p`, 'press Escape'],
	'actions/menu-developer': [`right ${row('other')} p`, 'press Escape', (p) => p.keyboard.down('Shift'), (p) => p.keyboard.up('Shift')],
	'actions/menu-reactions': [`right ${row('other')} p`, 'hover [data-menu-shortcut="2"]', 'wait 400', 'press 2', 'wait 300', `right ${row('other')} p`, openSubmenu, 'press ArrowRight', 'press ArrowDown', 'press Enter', 'wait 300'],
	'actions/menu-selection': [select('own'), rightAtStart('own'), 'press Escape', select('own'), rightAtStart('own'), `click ${line('Copy')} >> nth=0`, copied, select('own'), rightAtStart('own'), `click ${line('Search the web')}`],
	'actions/menu-commands': [`right ${row('own')} p`, `click ${line('Edit message')}`, `right ${row('other')} p`, `click ${line('Reply')}`, `right ${row('other')} p`, `click ${line('Copy text')}`, copied, `right ${row('other')} p`, `click ${line('Create thread')}`, `right ${row('other')} p`, `click ${line('Report message')}`, `right ${row('other')} p`, `click ${line('Mark as unread')}`, 'wait 300', `right ${row('other')} p`, `click ${line('Bookmark message')}`, 'wait 300', 'click [role="status"]', 'wait 400'],
	'actions/delete': [`right ${row('own')} p`, `click ${line('Delete message')}`, 'press Escape', `right ${row('long')} >> nth=0`, `click ${line('Delete message')}`, 'click [role="dialog"] button:has-text("Delete")', 'wait 400', `right ${row('own')} p`, shiftClick(line('Delete message')), 'wait 400'],
	'actions/pin': [`right ${row('pinned')} p`, `click ${line('Unpin message')}`, 'press Escape', `right ${row('files')}`, `click ${line('Pin message')}`, 'click [role="dialog"] button:has-text("Pin") >> nth=-1', 'wait 400', `right ${row('files')}`, shiftClick(line('Pin message')), 'wait 400'],
	'actions/in-list': ['right text=example.com/page', 'press Escape', 'right [aria-roledescription="Message"] >> nth=1', 'press Escape', 'right [aria-roledescription="Message"] >> nth=2', 'press Escape',
		'hover text=nobody may answer', 'hover text=example.com/page', ...press('button[aria-label="More"]'), 'mouse 300 600', 'press Escape', 'hover text=example.com/page', (p) => p.keyboard.down('Shift'), ...press('button[aria-label="Delete message"]'), (p) => p.keyboard.up('Shift'), 'wait 300'],
	'actions/forward': [open('own'), 'press Tab', 'press Tab', 'press Space', `hover ${place('Bea')} >> nth=0`, 'press Escape'],
	'actions/forward-previews': ['album', 'film', 'mature', 'again', 'preview', 'files'].flatMap((name) => [open(name), 'press Escape']),
	'actions/forward-search': [open('own'), ...['lo', '#', '#slow', '@', '@do', '!', '*', 'nothing like it', ''].map((text) => (p) => p.fill(search, text))],
	'actions/forward-slowmode': [stopClock, 'click #wait', open('own'), `click ${place('slow lane')}`, (p) => p.fill(search, 'slow too'), (p) => p.fill(search, ''), `click ${place('slow lane')}`, 'click [role="dialog"] button:has-text("Cancel")', goOn],
	'actions/forward-comment': [open('own'), `click ${place('lounge')}`, say('Look @be'), 'wait 300', 'press Tab', 'wait 300', 'click [role="dialog"] button[aria-label="Open emoji picker"]', 'wait 500', 'press Tab', 'press ArrowDown', 'press Enter', 'wait 300', 'press Escape', 'press Escape'],
	'actions/forward-several': [open('own'), ...Array(5).fill( 'click [role="dialog"] button[aria-pressed="false"]:not([disabled]):not(:has-text("slow")) >> nth=0'), say('Here'), `click ${send}`, 'wait 500'],
	'actions/forward-one': [open('own'), `click ${place('lounge')}`, `click ${send}`, 'wait 500', 'click [role="status"]', 'wait 400', open('own'), (p) => p.fill(search, 'lost'), `click ${place('lost property')}`, shiftClick(send), 'wait 500', 'click [role="status"]', 'wait 400'],
};
