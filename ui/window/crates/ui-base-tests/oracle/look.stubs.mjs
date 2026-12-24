// What stands above the settings and the theme and has no part in what is compared.
export default {
	'@app/features/platform/state/PersistentStorage': `
		export const flushAppStorageWrites = async () => {}, getAppStorageScope = () => 'unauthenticated';
		const all = new Set();
		const tell = (key, oldValue, newValue, source) => { for (const {f, o} of [...all]) if (!(o.key && key !== null && o.key !== key) && !(o.source && o.source !== 'any' && o.source !== source)) f({key, oldValue, newValue, source, storageType: 'local'}); };
		window.addEventListener('storage', e => tell(e.key, e.oldValue, e.newValue, 'external'));
		export default { getItem: k => localStorage.getItem(k),
			setItem(k, v) { const old = localStorage.getItem(k); localStorage.setItem(k, v); tell(k, old, v, 'local'); },
			removeItem(k) { const old = localStorage.getItem(k); localStorage.removeItem(k); tell(k, old, null, 'local'); },
			subscribe(f, o = {}) { const one = {f, o}; all.add(one); return () => all.delete(one); } };`,
	'@app/features/platform/state/PrebootMirror': `
		export const ZOOM_PREBOOT_MIRROR_STORAGE_KEY = 'fluxer:accessibility:zoom-preboot';
		export const readRawStorageItem = k => localStorage.getItem(k);
		export const writeRawStorageItem = (k, v) => v === null ? localStorage.removeItem(k) : localStorage.setItem(k, v);`,
	'@app/features/platform/utils/StoreInitialization': `export const initializeStore = (s, f) => void f();`,
	'@app/features/platform/utils/AppLogger': `export class Logger { debug() {} info() {} warn() {} error(...a) { console.warn(...a); } }`,
	'@app/features/ui/state/MobileLayout': `export default {isMobileLayout: () => false, enabled: false};`,
	'@app/features/ui/state/KeyboardMode': `import {makeAutoObservable} from 'mobx';
		class KeyboardMode { keyboardModeEnabled = false; constructor() { makeAutoObservable(this, {}, {autoBind: true}); }
			enterKeyboardMode(intro) { this.keyboardModeEnabled = true; if (intro) window.intro?.(); } exitKeyboardMode() { this.keyboardModeEnabled = false; } }
		export default new KeyboardMode();`,
	'@app/features/platform/components/router/RouterReact': `export const useLocation = () => ({pathname: window.path ?? '/channels/@me'});`,
	'@app/app/Routes': `export const Routes = {LOGIN: '/login', REGISTER: '/register', FORGOT_PASSWORD: '/forgot', RESET_PASSWORD: '/reset', RECOVER_ACCOUNT: '/recover', VERIFY_EMAIL: '/verify', AUTHORIZE_IP: '/authorize-ip', OAUTH_AUTHORIZE: '/oauth2/authorize'};`,
	'@app/features/platform/utils/ComponentBus': `export const ComponentBus = {dispatch: () => window.focus_box?.()};`,
	'@app/features/user/state/SyncedField': `export const fields = new Map(); export const makeSyncedField = async (store, config) => void fields.set(config.field, {store, config});`,
	'@fluxer/schema/src/domains/user/SyncedPreferencesCodec': `export const decodeSyncedPreferencesLenient = () => ({});`,
	'@app/features/ui/utils/NativeUtils': `export const getElectronAPI = () => null; export const isDesktop = () => false;`,
	'@app/features/platform/state/PersistentStorageBackend': `export const getPersistentStorageBackend = () => null;`,
	'@app/features/platform/state/ProtectedWebStorage': `export const getProtectedIndexedDB = () => window.indexedDB, getProtectedSessionStorage = () => sessionStorage;`,
	'@app/features/platform/utils/MobXPersistence': `export const makePersistent = async () => {};`,
	'@app/features/platform/utils/DesktopModuleAssets': `export const ensureDesktopModule = async () => true, isDesktopModuleUnavailable = () => false;`,
	'@app/features/platform/utils/LazyModuleLoader': `export const loadLazyModule = load => load();`,
	'@fluxer/desktop_ipc/src/ModuleContract': `export const DESKTOP_FONT_MODULE_NAMES = {};`,
	...Object.fromEntries(['NonLatin', 'JP', 'SC', 'TC', 'KR'].map(name => ['@app/features/theme/fonts/ScriptFaces' + name, `(window.faces ??= []).push('${name.toLowerCase()}'); export {};`])),
	'@app/features/theme_settings/state/ThemeSettingsState': `export default {themePreview: null};`,
	'@app/features/user/state/UserSettings': `export default {};`,
	'@app/features/user/commands/UserSettingsCommands': `import AccountTheme from '@app/features/theme/state/AccountTheme'; export const update = async ({theme}) => AccountTheme.updateServerTheme(theme);`,
	'@app/features/theme/utils/ThemeUtils': `export const buildThemeCssFetchUrl = ({mediaEndpoint: at}, id) => at ? at.replace(/\\/$/, '') + '/themes/' + id + '.css' : null;`,
	'@app/features/user/components/modals/tabs/appearance_tab/theme/ThemeUtils': `export const readFileText = file => file.text();`,
	'@app/features/messaging/state/AttachmentUrlRefresher': `export default {refresh: async url => { if (url.includes('late')) await new Promise(() => {}); return url.includes('fresh') ? url.split('?')[0] + '?ex=ffffffff&is=00000001&hm=' + 'a'.repeat(64) : url; }};`,
	'@app/features/app/state/RuntimeDocumentBranding': `export const syncThemeColorMeta = () => { const meta = document.head.querySelector('meta[name="theme-color"]:not([data-fluxer-branding])'); if (meta) meta.content = getComputedStyle(document.documentElement).backgroundColor; };`,
	'@lingui/core': `export const i18n = {_: (text, values) => text.replace(/\\{(\\w+)\\}/g, (_, name) => values[name])};`,
	'@lingui/core/macro': `export const msg = ({message}) => message;`,
};
