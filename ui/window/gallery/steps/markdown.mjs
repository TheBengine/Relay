// SPDX-License-Identifier: AGPL-3.0-or-later
const spoiler = '[data-flx$="spoiler-renderer.button.click"]';
export default {
	'markdown/code': ['hover pre', 'click [data-flx="ui.copy-button.button.copy"]', 'wait 2100'],
	'markdown/spoilers': [`click ${spoiler} >> nth=0`, `click ${spoiler} >> nth=1`],
	'markdown/spoiler-keys': ['press Tab', 'press Enter', 'press Tab', 'press Space'],
	'markdown/spoilers-together': [`click ${spoiler} >> nth=1`],
	'markdown/mentions': ['press Tab', 'press Tab'],
	'markdown/links': ['press Tab', 'hover [href="https://example.com/named"]', 'wait 300'],
	'markdown/pills': ['hover [data-flx="messaging.markdown.renderers.link-renderer.a"] >> nth=0', 'wait 300'],
	'markdown/timestamps': ['hover time >> nth=0', 'wait 500'],
	'markdown/emojis-plain': ['hover img >> nth=0', 'wait 900'],
};
