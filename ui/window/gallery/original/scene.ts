// SPDX-License-Identifier: AGPL-3.0-or-later
import type React from 'react';

export const scenes = new Map<string, React.FC>();
/** One control in one state (or a few beside each other). The Rust scene of the same name shows the same. */
export const scene = (name: string, component: React.FC) => scenes.set(name, component);
/** What a callback was given; both sides must say the same. */
export const log = (...parts: unknown[]) => (window as any).glog(parts.map(String).join(' '));
