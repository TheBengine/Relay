// SPDX-License-Identifier: AGPL-3.0-or-later
export default {
	'button/variants': ['hover button >> nth=1', 'down', 'up'],
	'button/clicks': ['click #a', 'press Tab', 'press Enter', 'press Space', 'press Shift+Tab', 'press Space', (p) => p.click('#b', {force: true}), 'click #c'],
};
