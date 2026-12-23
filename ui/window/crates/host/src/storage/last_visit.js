// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/BootStateWebStore.ts
// What was shown last, one record for each channel, sealed with a key of the account that cannot be read out.

const NAME = 'relay-last-visit', KEYS = 'keys', PAGES = 'pages';
const MAX_AGE = 30 * 24 * 60 * 60 * 1000;

const settle = (request) => new Promise((resolve, reject) => {
	request.onsuccess = () => resolve(request.result);
	request.onerror = () => reject(request.error);
});
const completion = (transaction) => new Promise((resolve, reject) => {
	transaction.oncomplete = () => resolve();
	transaction.onerror = transaction.onabort = () => reject(transaction.error);
});

let database;
function open() {
	if (!database) {
		const request = indexedDB.open(NAME, 1);
		request.onupgradeneeded = () => {
			request.result.createObjectStore(KEYS);
			request.result.createObjectStore(PAGES);
		};
		const opening = settle(request).then((db) => {
			db.onversionchange = () => {
				db.close();
				database = undefined;
			};
			return db;
		});
		opening.catch(() => {
			database = undefined;
		});
		database = opening;
	}
	return database;
}

const pagesOf = (account) => IDBKeyRange.bound([account], [account, []]);
const sealedFor = (account, channel) => new TextEncoder().encode(`relay-last-visit|1|${account}|${channel}`);
const through = (bytes, stream) => new Response(new Blob([bytes]).stream().pipeThrough(stream));

async function keyOf(db, account, make) {
	const known = await settle(db.transaction(KEYS).objectStore(KEYS).get(account));
	if (known || !make) return known;
	const key = await crypto.subtle.generateKey({name: 'AES-GCM', length: 256}, false, ['encrypt', 'decrypt']);
	const transaction = db.transaction(KEYS, 'readwrite');
	transaction.objectStore(KEYS).put(key, account);
	await completion(transaction);
	return key;
}

// One after the other: what is forgotten must not be written again by a write that had begun before.
let last = Promise.resolve();
const queue = (work) => (last = last.catch(() => undefined).then(work));

/// Channel, text, channel, text, ...
export function read(account) {
	return queue(async () => {
		const db = await open();
		const key = await keyOf(db, account, false);
		if (!key) return [];
		const pages = db.transaction(PAGES).objectStore(PAGES);
		const [ids, records] = await Promise.all([settle(pages.getAllKeys(pagesOf(account))), settle(pages.getAll(pagesOf(account)))]);
		const opened = await Promise.all(ids.map(async ([, channel], at) => {
			const {iv, sealed, writtenAt} = records[at];
			if (Date.now() - writtenAt > MAX_AGE) return [];
			try {
				const packed = await crypto.subtle.decrypt({name: 'AES-GCM', iv, additionalData: sealedFor(account, channel)}, key, sealed);
				return [channel, await through(packed, new DecompressionStream('gzip')).text()];
			} catch {
				return [];
			}
		}));
		return opened.flat();
	});
}

/// Writes the `pages` (channel, text, ...) and forgets all channels that are not in `keep`.
export function write(account, pages, keep) {
	return queue(async () => {
		const db = await open();
		const key = await keyOf(db, account, true);
		const records = [];
		for (let at = 0; at < pages.length; at += 2) {
			const channel = pages[at];
			const packed = await through(new TextEncoder().encode(pages[at + 1]), new CompressionStream('gzip')).arrayBuffer();
			const iv = crypto.getRandomValues(new Uint8Array(12));
			const sealed = await crypto.subtle.encrypt({name: 'AES-GCM', iv, additionalData: sealedFor(account, channel)}, key, packed);
			records.push([channel, {iv, sealed, writtenAt: Date.now()}]);
		}
		const transaction = db.transaction(PAGES, 'readwrite');
		const store = transaction.objectStore(PAGES);
		for (const [channel, record] of records) store.put(record, [account, channel]);
		const kept = new Set(keep);
		store.getAllKeys(pagesOf(account)).onsuccess = ({target}) => {
			for (const id of target.result) if (!kept.has(id[1])) store.delete(id);
		};
		await completion(transaction);
	});
}

export function forget(account) {
	return queue(async () => {
		const db = await open();
		const transaction = db.transaction([KEYS, PAGES], 'readwrite');
		transaction.objectStore(KEYS).delete(account);
		transaction.objectStore(PAGES).delete(pagesOf(account));
		await completion(transaction);
	});
}
