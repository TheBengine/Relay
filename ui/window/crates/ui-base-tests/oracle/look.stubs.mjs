// What stands above the settings and the theme and has no part in what is compared.
export default {
	'@app/features/platform/state/PersistentStorage': `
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
	'@app/features/ui/state/KeyboardMode': `export default {enterKeyboardMode() {}};`,
	'@app/features/user/state/SyncedField': `export const fields = new Map(); export const makeSyncedField = async (store, config) => void fields.set(config.field, {store, config});`,
	'@fluxer/schema/src/domains/user/SyncedPreferencesCodec': `export const decodeSyncedPreferencesLenient = () => ({});`,
	'@app/features/ui/utils/NativeUtils': `export const getElectronAPI = () => null; export const isDesktop = () => false;`,
};
