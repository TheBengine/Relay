// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/BootStateWebStore.ts

// The same database, keys and mark as the present window, so that whoever signs out in one is forgotten in both.
// The format and the build have names of their own (scripts/page.py): neither window shows what the other kept.

// Taken while the page loads: the start hides them (`view::dom::protect_storage`).
const {localStorage, indexedDB} = window;

const NAME = 'fluxer-boot-state', KEYS = 'keys', STATES = 'states', MARK = 'fluxer:boot-state:accounts';
const MAX_ACCOUNTS = 10, MAX_AGE_MS = 30 * 24 * 60 * 60 * 1000, MAX_BYTES = 48 * 1024 * 1024;
const encoder = new TextEncoder();
const attribute = (name) => document.querySelector('meta[name="relay-boot-state"]')?.getAttribute(name) ?? 'dev';
const FORMAT = attribute('data-format'), BUILD = attribute('content');

const settle = (request) => new Promise((resolve, reject) => {
	request.onsuccess = () => resolve(request.result);
	request.onerror = () => reject(request.error);
});
const completion = (transaction) => new Promise((resolve, reject) => {
	transaction.oncomplete = () => resolve();
	transaction.onerror = transaction.onabort = () => reject(transaction.error);
});

let database = null, queue = Promise.resolve();
/** The picture that was taken last: its id and its text. */
let picture = null;

/** One after another. */
function enqueue(task) {
	const run = queue.then(task);
	queue = run.catch(() => undefined);
	return run;
}

export function is_usable() {
	return indexedDB !== undefined && crypto?.subtle !== undefined && typeof CompressionStream === 'function';
}

function open() {
	if (database !== null) return database;
	const request = indexedDB.open(NAME, 1);
	request.onupgradeneeded = () => {
		for (const store of [KEYS, STATES]) {
			if (!request.result.objectStoreNames.contains(store)) request.result.createObjectStore(store);
		}
	};
	const opened = settle(request).then((db) => {
		db.onversionchange = () => {
			db.close();
			database = null;
		};
		return db;
	});
	opened.catch(() => {
		database = null;
	});
	return (database = opened);
}

async function idOf(accountKey) {
	const digest = await crypto.subtle.digest('SHA-256', encoder.encode(`fluxer-boot-state:v1:${accountKey}`));
	return Array.from(new Uint8Array(digest, 0, 20), (byte) => byte.toString(16).padStart(2, '0')).join('');
}

function readMark() {
	try {
		const mark = JSON.parse(localStorage.getItem(MARK) ?? 'null');
		return typeof mark?.f === 'string' && Array.isArray(mark.a) ? mark : null;
	} catch {
		return null;
	}
}

function writeMark(format, accounts) {
	if (accounts.length === 0) localStorage.removeItem(MARK);
	else localStorage.setItem(MARK, JSON.stringify({f: format, a: accounts}));
}

async function seal(key, bytes, prefix, version, accountId) {
	const packed = await new Response(new Blob([bytes]).stream().pipeThrough(new CompressionStream('deflate-raw'))).arrayBuffer();
	const iv = crypto.getRandomValues(new Uint8Array(12));
	const additionalData = encoder.encode(`${prefix}|${version}|${accountId}`);
	return {iv, ciphertext: await crypto.subtle.encrypt({name: 'AES-GCM', iv, additionalData}, key, packed)};
}

async function keyOf(db, accountId) {
	const known = await settle(db.transaction(KEYS, 'readonly').objectStore(KEYS).get(accountId));
	if (known instanceof CryptoKey) return known;
	const key = await crypto.subtle.generateKey({name: 'AES-GCM', length: 256}, false, ['encrypt', 'decrypt']);
	const transaction = db.transaction(KEYS, 'readwrite');
	transaction.objectStore(KEYS).put(key, accountId);
	await completion(transaction);
	return key;
}

async function remove(db, accountIds) {
	if (accountIds.length === 0) return;
	const transaction = db.transaction([KEYS, STATES], 'readwrite');
	for (const accountId of accountIds) {
		transaction.objectStore(STATES).delete(accountId);
		transaction.objectStore(KEYS).delete(accountId);
	}
	await completion(transaction);
}

async function evictStale(db) {
	const transaction = db.transaction([KEYS, STATES], 'readonly');
	const states = transaction.objectStore(STATES);
	const [ids, records, keys] = await Promise.all([
		settle(states.getAllKeys()),
		settle(states.getAll()),
		settle(transaction.objectStore(KEYS).getAllKeys()),
	]);
	const mark = readMark();
	const marked = new Map(await Promise.all((mark?.a ?? []).map(async (key) => [await idOf(key), key])));
	const kept = ids
		.map((id, index) => ({id: String(id), at: records[index]?.writtenAt ?? 0}))
		.filter((entry) => marked.has(entry.id) && Date.now() - entry.at <= MAX_AGE_MS)
		.sort((a, b) => b.at - a.at)
		.slice(0, MAX_ACCOUNTS)
		.map((entry) => entry.id);
	await remove(db, [...new Set([...ids, ...keys].map(String))].filter((id) => !kept.includes(id)));
	if (mark !== null) writeMark(mark.f, kept.reverse().map((id) => marked.get(id)));
}

/** Whose last visit the page began to read before anything else (`undefined`: nobody's). */
export function expected_account() {
	return window.__FLUXER_PREBOOT_BOOT_STATE__?.accountKey;
}

/** What was kept of `accountKey`, when it is there within `budget` ms of the opening of the page. */
export async function read(accountKey, budget) {
	const begun = window.__FLUXER_PREBOOT_BOOT_STATE__;
	delete window.__FLUXER_PREBOOT_BOOT_STATE__;
	if (begun === undefined || begun.accountKey !== accountKey) return undefined;
	let timer;
	const late = new Promise((resolve) => {
		timer = setTimeout(() => resolve({status: 'late'}), budget);
	});
	const result = await Promise.race([begun.result, late]);
	clearTimeout(timer);
	if (result.status === 'invalid') await forget(accountKey);
	return result.status === 'hit' ? result.payload : undefined;
}

export function keep_picture(text) {
	if (encoder.encode(text).byteLength > MAX_BYTES) return undefined;
	picture = {id: crypto.randomUUID(), text};
	return picture.id;
}

/** Whether it was written; `pictureId`: the picture that belongs to it. */
export function write(accountKey, payload, pictureId) {
	return enqueue(async () => {
		if (payload.byteLength > MAX_BYTES) return false;
		const [accountId, db] = await Promise.all([idOf(accountKey), open()]);
		const key = await keyOf(db, accountId);
		let frame;
		if (pictureId !== undefined && picture?.id === pictureId) {
			frame = {id: pictureId, build: BUILD, ...(await seal(key, encoder.encode(picture.text), 'FXBF', BUILD, accountId))};
		} else if (pictureId !== undefined) {
			const stored = await settle(db.transaction(STATES, 'readonly').objectStore(STATES).get(accountId));
			if (stored?.frame?.id === pictureId && stored.frame.build === BUILD) frame = stored.frame;
		}
		const sealed = await seal(key, payload, 'FXBS', FORMAT, accountId);
		const transaction = db.transaction(STATES, 'readwrite');
		transaction.objectStore(STATES).put({format: FORMAT, writtenAt: Date.now(), ...sealed, ...(frame && {frame})}, accountId);
		await completion(transaction);
		const mark = readMark();
		const others = mark?.f === FORMAT ? mark.a.filter((other) => other !== accountKey) : [];
		writeMark(FORMAT, [...others, accountKey].slice(-MAX_ACCOUNTS));
		await evictStale(db);
		return true;
	});
}

export function forget(accountKey) {
	picture = null;
	const mark = readMark();
	if (mark !== null) writeMark(mark.f, mark.a.filter((other) => other !== accountKey));
	return enqueue(async () => {
		const [accountId, db] = await Promise.all([idOf(accountKey), open()]);
		await remove(db, [accountId]);
	});
}

export function kept_accounts() {
	return readMark()?.a.map(String) ?? [];
}
