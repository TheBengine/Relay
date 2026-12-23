// SPDX-License-Identifier: AGPL-3.0-or-later
const picture = 'main img >> nth=0';
const by = (name) => `[data-flx="voice.media-player.${name}"]`;
const bar = by('media-progress-bar.container.key-down');
// Plays for a moment, stops and goes to a time that is the same on both sides.
const play = (button, kind) => async (p) => {
	await p.click(button);
	await p.waitForFunction((kind) => document.querySelector(kind).currentTime > 0.3, kind);
	await p.evaluate((kind) => { const media = document.querySelector(kind); media.pause(); media.currentTime = 4; }, kind);
	await p.waitForTimeout(700);
};
const drag = async (p) => {
	const box = await p.locator(bar).boundingBox();
	await p.mouse.move(box.x + box.width * 0.25, box.y + box.height / 2);
	await p.mouse.down();
	await p.mouse.move(box.x + box.width * 0.75, box.y + box.height / 2, {steps: 3});
	await p.waitForTimeout(300);
};
const at = (name) => `[data-flx="messaging.media-modal.${name}"]`;
// A click right after the pointer arrives comes before React has drawn the tooltip, and then it stays: nobody's hand does that.
const button = (name) => `${at('media-overlay-actions.action-bar')} button[aria-label="${name}"]`;
const zoomed = '[data-pan-zoom-measured-box] img';
const press = (selector) => async (p) => {
	await p.hover(selector);
	await p.waitForTimeout(150);
	await p.click(selector);
};
// Does the step, then stops the video that has begun, at the same time on both sides.
const still = (step) => async (p) => {
	await step(p);
	await p.waitForFunction(() => document.querySelector('[data-pan-zoom-measured-box] video')?.currentTime > 0.1);
	await p.evaluate(() => new Promise((drawn) => {
		const video = document.querySelector('[data-pan-zoom-measured-box] video');
		video.pause();
		video.requestVideoFrameCallback(() => drawn());
		video.currentTime = 4;
	}));
	await p.waitForTimeout(900);
};
const wheel = async (p) => { await p.mouse.wheel(60, 90); await p.waitForTimeout(200); };
const text = (name) => `[data-flx="channel.embeds.attachments.textual-attachment-${name}"]`;
const unfold = press(text('preview-footer.expand-button.toggle-expanded'));
const whole = press(text('preview-footer.control-button.open-fullscreen'));
const more = press(text('preview-footer.control-button.more-options'));
const language = press(text('language-combobox.trigger'));
const poll = (name) => `[data-flx="channel.poll.${name}"]`;
export default {
	'poll/one': [press(`${poll('choice-radio.toggle-answer')} >> nth=1`), 'wait 300', 'press ArrowDown', 'press ArrowDown', 'wait 300', 'press ArrowUp', 'press Tab', 'press Tab', press(poll('results-button.toggle-results')), 'wait 300', press(poll('results-button.toggle-results')), 'wait 300'],
	'poll/several': [press(`${poll('choice-checkbox.toggle-answer')} >> nth=1`), press(`${poll('choice-checkbox.toggle-answer')} >> nth=2`), 'wait 300', press(`${poll('choice-checkbox.toggle-answer')} >> nth=1`), 'press Tab', 'wait 300', press(poll('results-button.toggle-results')), 'wait 300', 'press Tab', 'press Tab'],
	'poll/voted': [`hover ${poll('votes-button.open-voters')} >> nth=0`, 'wait 300'],
	'text/plain': ['wait 300', `hover ${text('preview-footer.expand-button.toggle-expanded')}`, 'wait 300', 'press Tab', 'press Tab'],
	'text/open': [unfold, 'wait 400', unfold, 'wait 400'],
	'text/full': [whole, 'wait 700', 'press Escape', 'wait 700'],
	'text/language': [language, 'wait 400', `hover ${text('language-combobox.item')} >> nth=3`, 'wait 300', `click ${text('language-combobox.item')} >> nth=3`, 'wait 700'],
	'text/language-search': [language, 'wait 400', 'type rus', 'wait 300', 'press Enter', 'wait 700', language, 'wait 400', 'type qqq', 'wait 300', 'press Escape', 'wait 400'],
	'text/language-keys': [language, 'wait 400', 'press ArrowDown', 'press ArrowDown', 'wait 200', 'press ArrowUp', 'press ArrowUp', 'press ArrowUp', 'wait 300', 'press Escape', 'wait 400', 'press ArrowDown', 'wait 400', 'press Tab', 'wait 400'],
	'text/language-away': [language, 'wait 400', 'mouse 5 5', 'down', 'up', 'wait 400'],
	'text/menu': [more, 'wait 500', 'press ArrowDown', 'press ArrowDown', 'press Enter', 'wait 500', 'press Escape', 'wait 500'],
	'text/copy': [press('[data-flx="ui.copy-button.button.copy"]'), 'wait 300'],
	'text/csv-long': [unfold, 'wait 500'],
	'text/csv-full': [whole, 'wait 900'],
	'viewer/one': [
		`click ${picture}`, 'wait 700', `hover ${button('Zoom in')}`, 'wait 300', press(`${button('Zoom in')}`), 'wait 1200',
		press(`${button('Zoom in')}`), 'wait 1200', 'mouse 450 300', 'wait 400', wheel, 'down', 'mouse 380 250', 'wait 200', 'up', 'wait 300',
		`click ${zoomed}`, 'wait 1300', press(`${button('Zoom in')}`), 'wait 1200', press(`${button('Zoom out')}`), 'wait 1200', press(`${button('Rotate clockwise')}`), 'wait 700', press(`${button('Rotate counterclockwise')}`), 'wait 700',
		press(`${button('Rotate counterclockwise')}`), 'wait 700', press(`${button('Reset media position')}`), 'wait 1300', 'press Tab', 'press Tab', 'press Escape', 'wait 300',
	],
	'viewer/several': [
		`click ${picture}`, 'wait 700', 'press ArrowRight', 'wait 700', `click ${zoomed}`, 'wait 1300', 'press ArrowRight', 'wait 1300',
		press(`${at('floating-nav-button--2')}`), 'wait 700', `hover ${at('floating-nav-button')}`, 'wait 300', press(`${at('floating-nav-button')}`), 'wait 700',
		`click ${at('thumbnail-button.thumbnail-select')} >> nth=1`, 'wait 700', 'press ArrowLeft', 'wait 700', 'press End', 'wait 700', 'mouse 100 560', 'down', 'up', 'wait 300',
	],
	'viewer/two': [`click main img >> nth=1`, 'wait 700', 'press Tab', 'press Tab', 'press Tab', 'press Tab'],
	'viewer/gif': [`click ${picture}`, 'wait 700'],
	'viewer/giphy': [`click ${picture}`, 'wait 700'],
	'viewer/link': [`click ${picture}`, 'wait 700', `click ${zoomed}`, 'wait 1300', `click ${zoomed}`, 'wait 1300'],
	'viewer/video': [still((p) => p.click('main img >> nth=0')), async (p) => { await p.keyboard.press('ArrowRight'); await p.waitForTimeout(700); }, still((p) => p.keyboard.press('ArrowLeft')), 'mouse 60 300', 'down', 'up', 'wait 300'],
	'viewer/mixed': [`click ${picture}`, 'wait 700', still((p) => p.keyboard.press('ArrowRight')), 'press Escape', 'wait 300'],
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
	'media/audio': [
		'hover main audio >> xpath=..', 'wait 400', play(by('inline-audio-player.play-button.play-toggle'), 'audio'),
		`hover ${bar}`, 'wait 300', drag, 'up', 'wait 400', 'press ArrowLeft', 'wait 300',
		`click ${by('media-playback-rate.button.click')}`, `hover ${by('media-volume-control.container')}`, 'wait 500',
		`click ${by('media-volume-control.slider')}`, `click ${by('media-volume-control.container')} button`,
		'press ArrowDown', 'press m', 'mouse 2 2', 'wait 400', 'press Tab', 'press Tab', 'press Tab',
	],
	'media/video': [
		`hover ${by('video-player.container')}`, 'wait 500', play(by('video-player.poster-overlay.poster-click.button'), 'video[data-flx$="video-player.video"]'),
		'wait 300', `hover ${bar}`, 'wait 500', drag, 'up', 'wait 500', `hover ${by('media-vertical-volume-control.mute-button.mute-click')}`, 'wait 300',
		'press ArrowDown', 'press m', 'press m', `click ${by('media-playback-rate.button.click')}`, 'wait 700', 'press Home', 'wait 300', 'press 5', 'wait 400',
		`click ${by('media-fullscreen-button.button.click')}`, 'wait 1400', 'press Tab', 'press Tab', 'press f', 'wait 500',
	],
	'media/video-flat': [`hover ${by('video-player.container')}`, 'wait 500', 'press Tab', 'press Tab',
		play(by('video-player.poster-overlay.poster-click.button'), 'video[data-flx$="video-player.video"]'), 'press Tab'],
	'media/video-unsized': ['press Tab'],
};
