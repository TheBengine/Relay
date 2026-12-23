// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/state/PersistentStorageBackend.ts and AppStorageBroadcast.ts
// The same database, records and messages as the TypeScript window, so both windows share them.

// Taken now: `protect_storage` removes the name from the page.
const indexedDB = window.indexedDB;

const NAME = 'fluxer-app-storage', STORE = 'entries', BY_SCOPE = 'scope';
const TIMEOUT = 5000, BLOCKED_WAIT = 500, ATTEMPTS = 3;

class Temporary extends Error {}

let database = null, opening = null, wall = 0, seq = 0;

function openOnce() {
	return new Promise((resolve, reject) => {
		const request = indexedDB.open(NAME, 1);
		let over = false, blocked = false;
		let timer = setTimeout(() => fail(new Temporary('opening took too long')), TIMEOUT);
		const fail = (error) => {
			over = true;
			clearTimeout(timer);
			reject(error);
		};
		request.onblocked = () => {
			blocked = true;
			clearTimeout(timer);
			timer = setTimeout(() => fail(new Temporary('blocked')), BLOCKED_WAIT);
		};
		request.onupgradeneeded = () => {
			if (request.result.objectStoreNames.contains(STORE)) return;
			request.result.createObjectStore(STORE, {keyPath: 'id'}).createIndex(BY_SCOPE, 'scope', {unique: false});
		};
		request.onsuccess = () => {
			if (over) return request.result.close();
			over = true;
			clearTimeout(timer);
			resolve(request.result);
		};
		request.onerror = () => fail(blocked ? new Temporary('blocked') : request.error);
	});
}

async function openWithRetry() {
	for (let attempt = 1; ; attempt++) {
		try {
			const opened = await openOnce();
			const forget = () => {
				if (database === opened) database = null;
			};
			opened.onversionchange = () => {
				opened.close();
				forget();
			};
			opened.onclose = forget;
			return (database = opened);
		} catch (error) {
			if (error?.message !== 'blocked' || attempt === ATTEMPTS) throw error;
		}
	}
}

/// Answers whether the failure may be over next time: then the database is not given up.
export function is_temporary(error) {
	return error instanceof Temporary;
}

export async function open() {
	if (database) return;
	opening ??= openWithRetry().finally(() => {
		opening = null;
	});
	await opening;
}

async function run(mode, work) {
	await open();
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
			reject(transaction.error ?? new Error('the storage transaction was stopped'));
		};
		work(transaction.objectStore(STORE), (value) => {
			answer = value;
		});
	});
}

const isRecord = (record) => typeof record?.key === 'string' && typeof record.value === 'string';
const id = (scope, key) => JSON.stringify([scope, key]);

function each(request, visit) {
	request.onsuccess = () => {
		const cursor = request.result;
		if (!cursor) return;
		visit(cursor);
		cursor.continue();
	};
}

/// Everything of a scope: key, value, key, value, ...
export function load(scope) {
	return run('readonly', (store, answer) => {
		const all = [];
		answer(all);
		each(store.index(BY_SCOPE).openCursor(IDBKeyRange.only(scope)), ({value}) => {
			if (isRecord(value)) all.push(value.key, value.value);
		});
	});
}

export function read(scope, key) {
	return run('readonly', (store, answer) => {
		const request = store.get(id(scope, key));
		request.onsuccess = () => answer(isRecord(request.result) ? request.result.value : undefined);
	});
}

/// `writes`: scope, key, value, only if absent, scope, ...
export function write(writes) {
	return run('readwrite', (store) => {
		for (let at = 0; at < writes.length; at += 4) {
			const [scope, key, value, ifAbsent] = writes.slice(at, at + 4);
			wall = Math.max(Date.now(), wall);
			const record = {id: id(scope, key), scope, key, value, updatedAt: {wall, seq: ++seq}};
			if (!ifAbsent) {
				store.put(record);
				continue;
			}
			const existing = store.get(record.id);
			existing.onsuccess = () => existing.result == null && store.put(record);
		}
	});
}

export function remove(scope, key) {
	return run('readwrite', (store) => store.delete(id(scope, key)));
}

export function clear_scope(scope) {
	return run('readwrite', (store) =>
		each(store.index(BY_SCOPE).openKeyCursor(IDBKeyRange.only(scope)), (cursor) => store.delete(cursor.primaryKey)),
	);
}

export function clear_except(keys) {
	return run('readwrite', (store) =>
		each(store.openCursor(), (cursor) => {
			if (!isRecord(cursor.value) || !keys.includes(cursor.value.key)) cursor.delete();
		}),
	);
}

const clientId = crypto.randomUUID?.() ?? `${Date.now()}-${Math.random()}`;
let channel = null;

/// Tells `receive(kind, scope, key)` what other windows of the same origin wrote.
export function listen(receive) {
	try {
		channel = new BroadcastChannel('fluxer:app-storage');
	} catch (error) {
		console.warn('[Storage] Other windows cannot be told of changes', error);
		return;
	}
	channel.onmessage = ({data}) => {
		if (data === null || typeof data !== 'object' || typeof data.clientId !== 'string' || data.clientId === clientId) return;
		if (typeof data.scope !== 'string' || (data.key !== null && typeof data.key !== 'string')) return;
		receive(String(data.kind), data.scope, data.key ?? undefined);
	};
}

export function publish(kind, scope, key, generation) {
	try {
		channel?.postMessage({kind, scope, key: key ?? null, generation, clientId});
	} catch (error) {
		console.warn('[Storage] Other windows were not told of a change', error);
	}
}

/// Answers once no other window has the lock; the answer gives it back when it is called.
export function lock(name) {
	return new Promise((resolve) => {
		const free = () => resolve(() => {});
		if (typeof navigator.locks?.request !== 'function') return free();
		navigator.locks.request(name, () => new Promise((release) => resolve(release))).catch(free);
	});
}
