// SPDX-License-Identifier: AGPL-3.0-or-later
const picture = 'main img >> nth=0';
export default {
	'media/picture-wide': [`hover ${picture}`, 'wait 300', 'press Tab', 'press Tab'],
	'media/picture-described': [`hover ${picture}`, 'wait 300', 'press Tab', 'press Tab', 'press Tab', 'press Tab'],
	'media/picture-spoiler': ['press Tab', 'press Enter'],
	'media/gif': [`hover ${picture}`, 'wait 300', 'press Tab'],
	'media/mosaic-3': [`hover ${picture}`, 'wait 300', 'press Tab', 'press Tab'],
	'media/mosaic-4': ['press Tab', 'press Tab', 'press Tab', 'press Tab', 'press Enter'],
	'media/file': ['press Tab', 'press Tab'],
	'media/link-picture': ['hover main a', 'wait 300', 'press Tab', 'press Tab', `hover ${picture}`],
	'media/link-spoiler': ['press Tab', 'press Enter'],
	'media/rich': ['press Tab', 'press Tab', 'press Tab'],
	'media/forwarded': ['press Tab', 'press Tab', 'press Tab'],
};
