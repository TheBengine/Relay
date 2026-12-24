// What stands above panes and windows and has no part in what is compared.
import look from './look.stubs.mjs';
export default {
	...look,
	'@lingui/core/macro': `export const msg = text => text;`,
	'@lingui/react/macro': `export const useLingui = () => ({i18n: {_: text => text.message ?? text}});`,
	'@app/features/app/components/dialogs/ModalStack': `export const ModalStack = ({ownerDocument}) => <i data-layers={String(ownerDocument !== document)} />;`,
	'@app/features/ui/action_menu/ContextMenu': `export const ContextMenu = () => null;`,
	'@app/features/ui/components/SVGMasks': `export const SVGMasks = () => <i data-masks="" />;`,
	'@app/features/ui/popover/PopoverPopouts': `export const Popouts = () => null;`,
	'@app/features/ui/toast/Toasts': `export const Toasts = () => null;`,
	'@app/features/ui/state/LayerManager': `export default {observeDocument: () => (oracleLog('observe'), () => oracleLog('unobserve'))};`,
	'@app/features/ui/utils/NativeUtils': `export const getElectronAPI = () => null; export const isDesktop = () => false; export const getNativePlatformSync = () => 'linux';`,
	'@app/features/ui/tooltip/Tooltip': `export const Tooltip = ({children}) => children;`,
};
