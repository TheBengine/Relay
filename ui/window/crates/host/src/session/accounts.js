// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/state/BrowserAccountStorageRepository.ts
// The same database and records as the TypeScript window, so whoever is signed in there is signed in here.

// Taken now: `protect_storage` removes the name from the page.
const indexedDB = window.indexedDB;

const NAME = 'FluxerAccounts', VERSION = 2, STORE = 'accounts', TIMEOUT = 5000;

let opening = null;

function open() {
	opening ??= new Promise((resolve, reject) => {
		const timer = setTimeout(() => reject(new Error('opening the accounts took too long')), TIMEOUT);
		const request = indexedDB.open(NAME, VERSION);
		request.onupgradeneeded = () => {
			const database = request.result;
			if (!database.objectStoreNames.contains(STORE)) database.createObjectStore(STORE, {keyPath: 'userId'});
		};
		request.onsuccess = () => {
			clearTimeout(timer);
			const database = request.result;
			const forget = () => {
				opening = null;
			};
			database.onversionchange = () => {
				database.close();
				forget();
			};
			database.onclose = forget;
			resolve(database);
		};
		request.onerror = () => {
			clearTimeout(timer);
			reject(request.error);
		};
	}).catch((error) => {
		opening = null;
		throw error;
	});
	return opening;
}

async function run(mode, work) {
	const database = await open();
	return new Promise((resolve, reject) => {
		const transaction = database.transaction(STORE, mode);
		const timer = setTimeout(() => transaction.abort(), TIMEOUT);
		let answer;
		transaction.oncomplete = () => {
			clearTimeout(timer);
			resolve(answer);
		};
		transaction.onabort = () => {
			clearTimeout(timer);
			reject(transaction.error ?? new Error('the account transaction was stopped'));
		};
		work(transaction.objectStore(STORE), (value) => {
			answer = value;
		});
	});
}

/// All records, as JSON.
export function list() {
	return run('readonly', (store, answer) => {
		const request = store.getAll();
		request.onsuccess = () => answer(JSON.stringify(request.result));
	});
}

/// Changes the fields named in `change` (JSON), or makes the record from them and `initial`.
/// With `initial` empty, only a record that exists is changed.
export function put(userId, change, initial) {
	return run('readwrite', (store) => {
		const request = store.get(userId);
		request.onsuccess = () => {
			const existing = request.result ?? (initial === '' ? null : JSON.parse(initial));
			if (existing !== null) store.put({...existing, ...JSON.parse(change)});
		};
	});
}

export function remove(userId) {
	return run('readwrite', (store) => store.delete(userId));
}
