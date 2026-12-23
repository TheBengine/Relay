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
export default {
	'avatars/cutout-moves': ['click #typing', 'click #typing', 'click #idle', 'click #mobile', 'click #offline', 'click #typing', 'click #none', 'click #typing'],
	'avatars/loading': [
		serve, 'wait 300', 'click #ann', 'click #bob', 'click #broken', 'click #ann', 'click #none', 'click #late', 'click #ann', 'wait 1000',
		'click #later', 'wait 300', 'wait 900', 'click #toggle', 'click #toggle', 'click #broken', 'click #toggle', 'click #toggle',
		'click #heals', 'wait 300', 'wait 5000', 'click #ann', 'click #heals',
	],
	'avatars/hover-picture': ['hover [data-flx="ui.base-avatar.div"]', 'click #play', 'click #play', 'click #force', 'click #force'],
};
