// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Requests for messages that are still running, so the same page is not asked
 * for twice. A new session with Relay clears the messages and raises the
 * generation. An answer from before that is thrown away, so it must not stand
 * in for a new request: the channel would wait for it and stay empty.
 */
export class RunningFetches<T> {
	private readonly running = new Map<string, {generation: number; answer: Promise<T>}>();

	get(key: string, generation: number): Promise<T> | undefined {
		const entry = this.running.get(key);
		return entry?.generation === generation ? entry.answer : undefined;
	}

	add(key: string, generation: number, answer: Promise<T>): void {
		const entry = {generation, answer};
		this.running.set(key, entry);
		const finish = () => {
			if (this.running.get(key) === entry) this.running.delete(key);
		};
		void answer.then(finish, finish);
	}
}
