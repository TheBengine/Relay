// SPDX-License-Identifier: AGPL-3.0-or-later
// Coloured code is not here: the original's worker does not run in the gallery.
const article = '[role="article"]';
export default {
	'messages/compact': [`hover ${article} >> nth=1`],
	'messages/hover': [`hover ${article} >> nth=0`, `hover ${article} >> nth=1`, 'click [data-part="action-bar"]', `hover ${article} >> nth=3`, 'hover time >> nth=0', 'wait 900', 'mouse 890 630'],
	'messages/keyboard': ['press Tab', 'press Tab', 'press Tab', `focus ${article} >> nth=1`, 'press Enter', 'press Tab', `hover ${article} >> nth=3`],
	'messages/marked': [(p) => p.evaluate(() => document.querySelector('h3 button').click())],
	'messages/editing': ['click #compact', 'click #compact'],
	'messages/blocked': ['click [aria-expanded]', 'click #compact', 'click [aria-expanded]'],
};
