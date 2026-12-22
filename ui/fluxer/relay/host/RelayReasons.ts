// SPDX-License-Identifier: AGPL-3.0-or-later

// Fluxer's windows know their own servers' error codes and say "Something went
// wrong" to everything else. Relay answers a refused action with a sentence
// that says why ("Groups need your Relay account. Sign in to Friends first."),
// so that sentence is shown instead when it came just before.

const FRESH_MS = 2000;
/** Answers about the page's own requests, which say nothing to a person. */
const NOT_FOR_PEOPLE = new Set(['UNKNOWN_ROUTE', 'UNKNOWN_MEDIA']);
const SAYS_NOTHING = /something went wrong|try again|^failed to |^couldn['’]t /i;

let last: {reason: string; at: number} | null = null;

/** Called for every refused request (`HttpError` in EndpointError.ts). */
export function noteRefusal(method: string, status: number, body: unknown, now = Date.now()): void {
	if (method === 'GET' || status < 400 || status >= 600 || !body || typeof body !== 'object') return;
	const {code, message} = body as {code?: unknown; message?: unknown};
	if (typeof message !== 'string' || /^(invalid form body)?$/i.test(message.trim()) || NOT_FOR_PEOPLE.has(String(code))) return;
	last = {reason: message.trim(), at: now};
}

/** Relay's reason in place of a text that gives none; anything else unchanged. */
export function withRelayReason<T>(text: T, now = Date.now()): T | string {
	if (typeof text !== 'string' || !SAYS_NOTHING.test(text)) return text;
	return last && last.at <= now && now - last.at <= FRESH_MS ? last.reason : text;
}
