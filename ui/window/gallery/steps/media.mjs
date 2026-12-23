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
