// SPDX-License-Identifier: AGPL-3.0-or-later
// Lingui's compile step, done while running: enough for English texts.
import {i18n} from '@lingui/core';
import {useLingui as base} from '@lingui/react';
// The window speaks British English: what differs from the texts in the source.
import british from 'british-texts';
import {TranslationSafeMessage} from '@app/features/i18n/components/TranslationSafeMessage';
import {Children, cloneElement, isValidElement} from 'react';

const text = (s, v) =>
	british[s] ?? (typeof s === 'string' ? s : british[s[0]] && s.length === 1 ? british[s[0]] : s.reduce((a, p, i) => a + p + (i < v.length ? String(v[i]) : ''), ''));
export const msg = (d, ...v) =>
	Array.isArray(d) ? {id: text(d, v), message: text(d, v)} : {id: d.id ?? d.message, ...d, message: british[d.message] ?? d.message};
export const defineMessage = msg;
export const t = (d, ...v) => (Array.isArray(d) || typeof d === 'string' ? text(d, v) : i18n._(msg(d)));
/** As Lingui leaves it: texts beside each other are one text, also inside elements of the message. */
const joined = (children) => {
	const all = [];
	for (const child of Children.toArray(children)) {
		const is = typeof child === 'string' || typeof child === 'number';
		if (is && typeof all.at(-1) === 'string') all[all.length - 1] += child;
		else if (is) all.push(String(child));
		else all.push(isValidElement(child) && typeof child.type === 'string' && child.props.children != null ? cloneElement(child, undefined, joined(child.props.children)) : child);
	}
	return all.length === 1 ? (british[all[0]] ?? all[0]) : all;
};
export const Trans = ({children}) => <TranslationSafeMessage>{joined(children)}</TranslationSafeMessage>;
export const plural = (value, o) => { const n = typeof value === 'object' ? Object.values(value)[0] : value; return String(o[`=${n}`] ?? o[n === 1 ? 'one' : 'other'] ?? o.other).replace('#', n).replaceAll('...', '…'); }; // As the British texts have it.
export const Plural = ({value, ...o}) => <>{plural(value, o)}</>;
export const selectOrdinal = plural;
export const SelectOrdinal = Plural;
export const select = (v, o) => o[v] ?? o.other;
export const Select = ({value, ...o}) => <>{o[`_${value}`] ?? o.other}</>;
export const ph = (o) => Object.values(o)[0];
export const useLingui = () => ({...base(), t});
