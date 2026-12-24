// The stores around the message column; what is asked of them goes to the log. Classes have the names of the present window's sheet.
import fs from 'node:fs'; import path from 'node:path';
const assets = path.join(process.env.RW_HOME ?? '/tmp/rw/kit', 'web/assets');
const sheet = fs.readdirSync(assets).filter(f => f.endsWith('.css')).map(f => fs.readFileSync(path.join(assets, f), 'utf8')).join('\n');
const classes = (file, known) => `export default new Proxy({}, {get: (_, key) => '${file}.module__' + String(key) + '${sheet.match(new RegExp(`${file}\\\\.module__${known}(___\\w+)`))[1]}'})`;
const log = `const log = line => void globalThis.lines.push(line);`;
export default {
	'@app/features/ui/components/Scroller.module.css': classes('Scroller', 'scrollerWrap'),
	'@app/features/ui/scroller/ScrollerTrack.module.css': classes('ScrollerTrack', 'track'),
	'@app/features/accessibility/state/Accessibility': `export default globalThis.accessibility = {useSmoothScrolling: true, useReducedMotion: false, scrollToBottomOnMessageSend: true};`,
	'@app/features/ui/state/KeyboardMode': `export default globalThis.keyboard = {keyboardModeEnabled: false};`,
	'@app/features/app/state/ResettableStates': `export const ResettableStates = {register() {}};`,
	'@app/features/platform/utils/AppLogger': `export class Logger { debug() {} info() {} warn() {} error(...a) { console.warn(...a); } }`,
	'@app/features/app/hooks/usePressable': `export const usePressable = () => ({isPressed: false, pressableProps: {}}); export const isTouchDevice = false;`,
	'@app/features/ui/utils/WindowFocusInteractionGuard': `export const canUseWindowFocusedHoverControls = () => true; export const isUnfocusedFullyInteractive = () => true; export const subscribeWindowHoverControlsChange = () => () => {};`,
	'@app/features/ui/state/MobileLayout': `export default {enabled: false};`,
	'@app/features/platform/types/Platform': `export const Platform = {isMobileBrowser: false};`,
	'@app/features/ui/utils/NativeUtils': `export const isNativeMacOS = () => false;`,
	'@app/features/ui/state/Modal': `export default {hasModalOpen: () => !!globalThis.modal};`,
	'@app/features/search/state/QuickSwitcher': `export default {getIsOpen: () => !!globalThis.switcher};`,
	'@app/features/ui/state/ContextMenu': `import {observable} from 'mobx'; export const isContextMenuNodeTarget = t => t instanceof Node;
		const target = globalThis.menuTarget = observable.box(null, {deep: false}); export default {get contextMenu() { const t = target.get(); return t && {target: {target: t}}; }};`,
	'@app/features/messaging/commands/MessageCommands': `${log}
		export const fetchMessages = (c, before, after, limit) => log('fetch ' + (before ?? '-') + ' ' + (after ?? '-') + ' ' + limit);
		export const jumpToLiveEdge = (c, limit) => log('edge ' + limit);
		export const jumpToMessage = ({messageId, flash, jumpType}) => log('jump ' + messageId);`,
	'@app/features/messaging/state/MessagingMessages': `${log}
		export default { hasDeferredOlderMessages: () => (globalThis.model.deferred ?? 0) > 0,
			prependDeferredOlderMessages(c, n) { log('prepend ' + n); globalThis.model.deferred = 0; },
			handleClearJumpTarget: ({clearReturnTarget}) => log('clear' + (clearReturnTarget ? ' return' : '')),
			setPendingJumpDispatch: (c, {messageId}) => log('pending ' + messageId) };`,
	'@app/features/navigation/commands/NavigationCommands': `${log} export const navigateToMessage = (g, c, m) => log('navigate ' + g + ' ' + m);`,
	'@app/features/navigation/state/Navigation': `export default {guildId: '7', get channelId() { return globalThis.model.channel; }, get messageId() { return globalThis.model.at ?? null; }};`,
};
