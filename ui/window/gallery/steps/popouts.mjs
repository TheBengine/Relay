// SPDX-License-Identifier: AGPL-3.0-or-later
const down = (count) => Array(count).fill('press ArrowDown');
export default {
	'popouts/searchable-list': [
		...down(2), 'press End', 'press ArrowDown', 'press ArrowUp', 'press Home', 'press PageDown', 'press PageDown', 'press PageDown', 'press PageUp', 'press Enter', 'press Escape',
		'type apple', 'press ArrowDown', 'press Enter', 'press ArrowDown', 'press Control+a', 'type ecl', 'press Enter', 'press Control+a', 'type id3', 'press Control+a', 'type zz', 'press ArrowDown', 'press Enter',
		'press Control+a', 'press Backspace', 'hover [role="option"] >> nth=2', 'hover [role="option"] >> nth=3', 'right [role="option"] >> nth=3', 'click [role="option"] >> nth=3', 'press ArrowDown', 'mouse 899 639',
	],
	'popouts/searchable-list-chosen': ['press Escape', 'type b', 'press Backspace', ...down(12)],
	'popouts/searchable-list-outside': [...down(12), 'type x', 'press Backspace', 'type no', 'press ArrowDown', 'press Backspace'],
	'popouts/searchable-list-opened': ['click #open', 'wait 400', 'press ArrowDown', 'press Enter', 'press Escape', 'wait 400', 'click #open', 'wait 400', 'click [role="option"] >> nth=1'],
};
