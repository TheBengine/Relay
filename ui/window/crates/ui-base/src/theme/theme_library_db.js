// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/utils/ThemeLibraryDb.ts and features/platform/utils/BlobDataUrl.ts
// The same database as the TypeScript window.

// Taken now: `protect_storage` removes the name from the page.
const indexedDB = window.indexedDB;

const THEMES = 'themes', ASSETS = 'assets', LOCAL_FILES = 'localFiles', META = 'meta';

let opening = null;

function database() {
	if (opening) return opening;
	const promise = new Promise((resolve, reject) => {
		if (!indexedDB) return reject(new Error('IndexedDB unavailable'));
		const request = indexedDB.open('fluxer-theme-library', 1);
		request.onupgradeneeded = () => {
			const db = request.result;
			for (const name of [THEMES, ASSETS, LOCAL_FILES]) {
				if (!db.objectStoreNames.contains(name)) db.createObjectStore(name, {keyPath: 'id'});
			}
			if (!db.objectStoreNames.contains(META)) db.createObjectStore(META);
		};
		request.onsuccess = () => {
			const db = request.result;
			db.onversionchange = () => {
				db.close();
				opening = null;
			};
			resolve(db);
		};
		request.onerror = () => reject(request.error ?? new Error('Failed to open theme library database'));
		request.onblocked = () => reject(new Error('Theme library database upgrade is blocked by another window'));
	});
	promise.catch(() => {
		if (opening === promise) opening = null;
	});
	return (opening = promise);
}

async function run(name, mode, work) {
	const transaction = (await database()).transaction(name, mode);
	return new Promise((resolve, reject) => {
		const request = work(transaction.objectStore(name));
		transaction.oncomplete = () => resolve(request.result);
		transaction.onerror = transaction.onabort = () => reject(transaction.error ?? new Error('IndexedDB transaction failed'));
	});
}

/** What stood here before it moved to the other storage: `[themes, local files, ids]` as JSON. */
export async function legacy() {
	const all = await Promise.all([
		run(THEMES, 'readonly', (store) => store.getAll()),
		run(LOCAL_FILES, 'readonly', (store) => store.getAll()),
		run(META, 'readonly', (store) => store.get('enabledThemeIds')),
	]);
	all[2] = Array.isArray(all[2]) ? all[2].filter((id) => typeof id === 'string') : [];
	return all.map((value) => JSON.stringify(value));
}

export const assets = () => run(ASSETS, 'readonly', (store) => store.getAll());
export const put_asset = (asset) => run(ASSETS, 'readwrite', (store) => store.put(asset));
export const delete_asset = (id) => run(ASSETS, 'readwrite', (store) => store.delete(id));
export const clear_assets = () => run(ASSETS, 'readwrite', (store) => store.clear());

export const blob_to_data_url = (blob) => new Promise((resolve, reject) => {
	const reader = new FileReader();
	reader.onload = () => resolve(reader.result);
	reader.onerror = () => reject(reader.error);
	reader.readAsDataURL(blob);
});
export const data_url_to_blob = async (url) => (await fetch(url)).blob();
export const blob_text = (blob) => blob.text();
