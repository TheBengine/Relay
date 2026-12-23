// What stands above tooltips and popouts and has no part in what is compared.
import look from './look.stubs.mjs';
export default {
	...look,
	'@app/features/ui/state/KeyboardMode': `import {observable} from 'mobx'; const mode = observable({keyboardModeEnabled: false, enterKeyboardMode() { mode.keyboardModeEnabled = true; }}); export default mode;`,
	'@app/features/ui/state/ContextMenu': `import {observable} from 'mobx'; export const menu = observable({open: false}); export default {getContextMenu: () => (menu.open ? {} : null)};`,
	'@app/features/ui/commands/ToastCommands': `export const createToast = () => {};`,
	'@app/features/ui/commands/ModalCommands': `export const popAll = () => {};`,
	'@app/features/boot_state/BootHydration': `export const flushBootHydration = () => {};`,
	'@app/features/platform/utils/ComponentBus': `export const ComponentBus = {subscribe: () => {}, unsubscribe: () => {}};`,
	'@app/features/platform/utils/AutofocusUtils': `export const shouldDisableAutofocusOnMobile = () => false;`,
	'@app/features/input/utils/KeyboardUtils': `export const isKeyboardActivationKey = (key) => key === 'Enter' || key === ' ' || key === 'Spacebar' || key === 'Space';`,
	'@lingui/react': `import {createContext} from 'react'; export const LinguiContext = createContext(null);`,
};
