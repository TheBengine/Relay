// The same as src/lib.rs, with the source's own shortcuts. Everything around them that is not in `real` of run.mjs is
// answered by `around` below or does nothing.
import KeybindManager from '@app/features/app/keybindings/KeybindManager';
import Keybind from '@app/features/input/state/InputKeybind';
import {isAccountKeybindCommand} from '@app/features/input/state/input_keybind/KeybindCommands';
import {formatKeyCombo} from '@app/features/input/utils/KeybindUtils';
import {relayHasShortcut} from '@app/relay/host/RelayKeybinds';
import {runInAction} from 'mobx';
import {now, NavigationState} from 'around';

const i18n = {_: (d: any, values?: any) => (typeof d === 'string' ? d : d.message).replace(/\{(\w+)\}/g, (all: string, name: string) => (values ?? d.values)?.[name] ?? all)} as any;
declare const KEYBIND_COMMANDS: any;
let log: Array<unknown> = [];
const pascal = (text: string | undefined) => (text ? text.replace(/(^|_)(.)/g, (_, __, c) => c.toUpperCase()) : null);

export function set(json: string) {
	Object.keys(now).forEach((key) => delete now[key]);
	Object.assign(now, JSON.parse(json));
	runInAction(() => (NavigationState.pathname = now.away ? '/login' : '/channels/@me'));
	Keybind.unmuteActions(KEYBIND_COMMANDS as any);
	if (now.muted) Keybind.muteActions([now.muted]);
}
export async function boot() {
	set('{}');
	await new Promise((resolve) => setTimeout(resolve, 50));
	Keybind.setI18n(i18n);
	await KeybindManager.init(i18n);
	for (const action of KEYBIND_COMMANDS as any)
		if (relayHasShortcut(action) || !isAccountKeybindCommand(action))
			KeybindManager.register(action, (p: any) => log.push([action, p.type === 'press', p.sourceId, Boolean(p.shiftKey)]));
	KeybindManager.suspend();
	KeybindManager.resume();
}
export function customs(json: string) {
	const asked = JSON.parse(json);
	return runInAction(() => {
		Keybind.resetCustomKeybinds();
		Keybind.setDisableBuiltinKeybinds(asked.disableBuiltin === true);
		Keybind.setTransmitMode(asked.ptt ? 'voice_push_to_talk' : 'voice_activity');
		const ids = (asked.customs ?? []).map((wanted: any) => {
			const {id} = Keybind.addCustomKeybind();
			Keybind.updateCustomKeybind(id, wanted);
			return id;
		});
		return JSON.stringify(ids);
	});
}
const shown = (c: any) => ({
	action: c.action, label: c.label, combo: c.combo, text: formatKeyCombo(i18n, c.combo), section: pascal(c.section),
	flags: [c.assignable, c.ignoreWhileTyping, c.allowGlobal, c.requiresKeyboardMode, c.requiresMessageFocus, c.informationalOnly, c.hideFromDefaults].map(Boolean),
	kind: pascal(c.defaultsShortcutDisplayKind), editable: pascal(c.editableFocusBehavior),
});
export function answers() {
	return JSON.stringify({
		each: (KEYBIND_COMMANDS as any).map((action: any) => [
			action, Keybind.getDefaultByAction(action) ? shown(Keybind.getByAction(action)) : null, Keybind.getActiveCombosForAction(action),
			Keybind.isBuiltinDisabled(action), Keybind.isActionGlobal(action), Keybind.isActionGlobalCapable(action),
		]),
		defaults: Keybind.getDefaults().map(shown), customs: Keybind.getCustomKeybinds(),
		modes: [Keybind.isPushToTalkEffective(), Keybind.isPushToMuteEffective(), Keybind.hasPushToTalkKeybind()],
	});
}
export const suspend = (yes: boolean) => (yes ? KeybindManager.suspend() : KeybindManager.resume());
export function told() {
	const before = JSON.stringify(log);
	log = [];
	return before;
}
