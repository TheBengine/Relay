// SPDX-License-Identifier: AGPL-3.0-or-later
const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><path fill="navy" d="M0 0h64v64H0z"/><circle cx="40" cy="40" r="20" fill="lime"/></svg>';
const good = {contentType: 'image/svg+xml', body: svg};
/** Pictures that come after 600 ms and after 900 ms, one that is no picture the first time. */
const serve = async (page) => {
	let asked = 0;
	await page.unroute('**/pictures/*');
	await page.route('**/pictures/*', async (route) => {
		const url = route.request().url();
		if (url.endsWith('heals.svg')) return route.fulfill(asked++ ? good : {contentType: 'image/svg+xml', body: 'nothing'});
		await new Promise((r) => setTimeout(r, url.endsWith('later.svg') ? 900 : 600));
		return route.fulfill(good);
	});
};
/** All pictures are there, or known to be missing. */
const show = async (page) => { await page.click('#show'); await page.waitForTimeout(700); };
export default {
	'avatars/cutout-moves': ['click #typing', 'click #typing', 'click #idle', 'click #mobile', 'click #offline', 'click #typing', 'click #none', 'click #typing'],
	'avatars/loading': [
		serve, 'wait 300', 'click #ann', 'click #bob', 'click #broken', 'click #ann', 'click #none', 'click #late', 'click #ann', 'wait 1000',
		'click #later', 'wait 300', 'wait 900', 'click #toggle', 'click #toggle', 'click #broken', 'click #toggle', 'click #toggle',
		'click #heals', 'wait 300', 'wait 5000', 'click #ann', 'click #heals',
	],
	'avatars/people': [show, 'hover [data-flx="moves"]', 'wait 300', 'mouse 899 639', 'click #force', 'wait 300', 'click #force', 'click #ignoring', 'wait 300', 'click #ignoring', 'hover [data-flx="own-member"]', 'wait 300'],
	'avatars/status-aware': [show],
	'avatars/mock': [show],
	'avatars/voice': [show, 'click #speak', 'wait 300', 'click #speak'],
	'avatars/stack': [show, 'hover [data-flx="ui.avatars.avatar-stack.avatar-button"] >> nth=1', 'wait 700', 'hover [data-flx="ui.avatars.avatar-stack.avatar-content"] >> nth=1', 'wait 700', 'mouse 899 639', 'hover [data-flx$="avatar-context-menu-wrap.user-context-menu"] >> nth=5', 'wait 700', 'right [data-flx$="avatar-context-menu-wrap.user-context-menu"] >> nth=5', 'wait 700', 'press Tab', 'press Tab'],
	'avatars/guild-icon': ['hover [data-flx="moves"]', 'wait 300', 'mouse 899 639', 'click #other', 'click #a_moving', 'click #still', 'click #none', 'click #still'],
	'avatars/mentions': ['click #n1', 'wait 1200', 'click #n5', 'wait 100', 'click #n200', 'click #n0', 'wait 1200', 'click #n1', 'click #n0'],
	'avatars/hover-picture': ['hover [data-flx="ui.base-avatar.div"]', 'click #play', 'click #play', 'click #force', 'click #force'],
};
