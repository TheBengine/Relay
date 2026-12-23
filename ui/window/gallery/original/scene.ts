// SPDX-License-Identifier: AGPL-3.0-or-later
import type React from 'react';

export const scenes = new Map<string, React.FC>();
/** One control in one state (or a few beside each other). The Rust scene of the same name shows the same. */
export const scene = (name: string, component: React.FC) => scenes.set(name, component);
/** What a callback was given; both sides must say the same. */
export const log = (...parts: unknown[]) => (window as any).glog(parts.map(String).join(' '));

type Answer = [store: object, name: string, value: unknown];
/** Answers of our own in place of a store's, from `put` until `takeBack`: other scenes need the store itself. */
export const answers = (all: Array<Answer>) => {
	let before: Array<[object, string, PropertyDescriptor | undefined]> = [];
	return {
		put: () => {
			if (before.length) return;
			before = all.map(([store, name]) => [store, name, Object.getOwnPropertyDescriptor(store, name)]);
			for (const [store, name, value] of all) Object.defineProperty(store, name, {configurable: true, writable: true, value});
		},
		takeBack: () => {
			for (const [store, name, was] of before.splice(0)) was ? Object.defineProperty(store, name, was) : delete (store as any)[name];
		},
	};
};
