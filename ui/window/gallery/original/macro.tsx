// SPDX-License-Identifier: AGPL-3.0-or-later
// Lingui's compile step, done while running: enough for English texts.
import {i18n} from '@lingui/core';
import {useLingui as base} from '@lingui/react';

const text = (s, v) =>
	typeof s === 'string' ? s : s.reduce((a, p, i) => a + p + (i < v.length ? String(v[i]) : ''), '');
export const msg = (d, ...v) =>
	Array.isArray(d) ? {id: text(d, v), message: text(d, v)} : {id: d.id ?? d.message, ...d};
export const defineMessage = msg;
export const t = (d, ...v) => (Array.isArray(d) || typeof d === 'string' ? text(d, v) : i18n._(msg(d)));
export const Trans = ({children}) => <>{children}</>;
export const plural = (value, o) => { const n = typeof value === 'object' ? Object.values(value)[0] : value; return String(o[`=${n}`] ?? o[n === 1 ? 'one' : 'other'] ?? o.other).replace('#', n); };
export const Plural = ({value, ...o}) => <>{plural(value, o)}</>;
export const selectOrdinal = plural;
export const SelectOrdinal = Plural;
export const select = (v, o) => o[v] ?? o.other;
export const Select = ({value, ...o}) => <>{o[`_${value}`] ?? o.other}</>;
export const ph = (o) => Object.values(o)[0];
export const useLingui = () => ({...base(), t});
