// SPDX-License-Identifier: AGPL-3.0-or-later
//
// What the phone's back button does in Relay: close what lies on top, then go
// from a conversation to its list, then to the first screen. Fluxer's own way
// is the browser's history, which walks back through every channel visited.

import {Routes} from '@app/app/Routes';
import {parseMobilePaneRoute} from '@app/features/app/components/layout/MobileChatPager';
import Channels from '@app/features/channel/state/Channels';
import * as NavigationCommands from '@app/features/navigation/commands/NavigationCommands';
import * as RouterUtils from '@app/features/navigation/utils/RouterUtils';
import LayerManager from '@app/features/ui/state/LayerManager';
import {onPhone, onPhoneBack} from '../host/RelayPhone';

/** Dialogs, sheets and the chat beside a call each have an entry of their own in the history. */
export function isOverlayEntry(state: unknown): boolean {
	if (state === null || typeof state !== 'object') return false;
	return 'modal' in state || 'bottomSheet' in state || '__fluxer_mobile_voice_text_chat' in state;
}

function escape(): boolean {
	const key = new KeyboardEvent('keydown', {key: 'Escape', bubbles: true, cancelable: true});
	return !document.dispatchEvent(key);
}

function up(): boolean {
	const path = window.location.pathname;
	if (path === Routes.YOU || path === Routes.NOTIFICATIONS) {
		RouterUtils.transitionTo(Routes.ME);
		return true;
	}
	const route = parseMobilePaneRoute(path);
	if (!route?.chat) return false;
	const channel = Channels.getChannel(path.split('/')[3]);
	if (channel?.isThread() && channel.guildId && channel.parentId) {
		NavigationCommands.selectChannel(channel.guildId, channel.parentId);
	} else {
		NavigationCommands.selectChannel(route.scope);
	}
	return true;
}

/** The arrow above a page of settings: to the list of settings first, then out. */
function settingsArrow(): boolean {
	const top = [...document.querySelectorAll('[role=dialog],[role=alertdialog]')].pop();
	const arrow = top?.querySelector<HTMLButtonElement>('button[data-flx^="app.mobile-settings-components.mobile-header"]');
	arrow?.click();
	return arrow != null;
}

export function startPhoneBack(): void {
	if (!onPhone) return;
	onPhoneBack(() => {
		if (LayerManager.hasType('contextmenu') || LayerManager.hasType('popout')) return escape();
		if (settingsArrow()) return true;
		if (isOverlayEntry(window.history.state)) {
			window.history.back();
			return true;
		}
		return (LayerManager.hasType('modal') && escape()) || up();
	});
}
