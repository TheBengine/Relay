#!/usr/bin/env -S node --experimental-transform-types --no-warnings
// scripts/constants.mjs: writes what is a plain table in the source into crates/base/src/generated/:
// constants.rs (packages/constants), texts.rs (shared texts), permission_texts.rs (names of permissions).
import fs from 'node:fs'; import path from 'node:path'; import {registerHooks} from 'node:module'; import {pathToFileURL} from 'node:url';
const src = path.join(process.env.RW_HOME ?? '/tmp/rw/kit', 'src'), out = new URL('../crates/base/src/generated/', import.meta.url).pathname;
fs.mkdirSync(out, {recursive: true});
registerHooks({resolve(name, context, next) {
	const m = /^@fluxer\/([^/]+)\/(.+)$/.exec(name); if (!m) return next(name, context);
	return {url: pathToFileURL(path.join(src, 'packages', m[1], m[2] + '.ts')).href, format: 'module-typescript', shortCircuit: true};
}});
const head = from => `// SPDX-License-Identifier: AGPL-3.0-or-later\n// Written by scripts/constants.mjs from ${from}. Do not edit.\n`;
const snake = n => n.replace(/([a-z0-9])([A-Z])/g, '$1_$2').replace(/([A-Z])([A-Z][a-z])/g, '$1_$2').replace(/[^A-Za-z0-9]+/g, '_');
const SCREAM = n => { const s = snake(n).toUpperCase(); return /^\d/.test(s) ? '_' + s : s; };
const str = s => JSON.stringify(s).replace(/\\u([0-9a-f]{4})/g, '\\u{$1}');
const kind = v => typeof v === 'string' ? '&str' : typeof v === 'boolean' ? 'bool' : typeof v === 'bigint' ? 'u64' : typeof v !== 'number' ? null
	: !Number.isInteger(v) ? 'f64' : v < 0 ? 'i64' : v <= 0xffffffff ? 'u32' : 'u64';
const common = values => { const k = [...new Set(values.map(kind))]; if (!k.length || k.includes(null)) return null; if (k.length === 1) return k[0];
	return k.some(x => x === '&str' || x === 'bool') ? null : k.includes('f64') ? 'f64' : k.includes('i64') ? 'i64' : 'u64'; };
const lit = (v, k) => k === '&str' ? str(v) : k === 'f64' && Number.isInteger(v) ? v + '.0' : String(v);

let text = head('packages/constants/src') + '#![allow(clippy::unreadable_literal)]\n', skipped = [];
for (const file of fs.readdirSync(path.join(src, 'packages/constants/src')).filter(f => /^\w+\.ts$/.test(f)).sort()) {
	const mod = await import(pathToFileURL(path.join(src, 'packages/constants/src', file)).href), items = [], own = fs.readFileSync(path.join(src, 'packages/constants/src', file), 'utf8');
	for (let [name, value] of Object.entries(mod)) {
		// An enum also maps its numbers back to names.
		if (new RegExp(`export enum ${name}\\b`).test(own)) value = Object.fromEntries(Object.entries(value).filter(([n]) => !/^\d/.test(n)));
		if (typeof value === 'function' || !new RegExp(`export (?:const|enum) ${name}\\b`).test(own)) continue;
		const list = value instanceof Set ? [...value] : Array.isArray(value) ? value : null;
		if (kind(value)) items.push(`    pub const ${SCREAM(name)}: ${kind(value)} = ${lit(value, kind(value))};`);
		else if (list && common(list)) items.push(`    pub const ${SCREAM(name)}: &[${common(list)}] = &[${list.map(v => lit(v, common(list))).join(', ')}];`);
		else if (!list && value && Object.getPrototypeOf(value) === Object.prototype && common(Object.values(value)) && new Set(Object.keys(value).map(SCREAM)).size === Object.keys(value).length) {
			const k = common(Object.values(value));
			items.push(`    pub mod ${snake(name).toLowerCase()} {\n` + Object.entries(value).map(([n, v]) => `        pub const ${SCREAM(n)}: ${k} = ${lit(v, k)};\n`).join('')
				+ `        pub const ENTRIES: &[(&str, ${k})] = &[${Object.keys(value).map(n => `(${str(n)}, ${SCREAM(n)})`).join(', ')}];\n    }`);
		} else skipped.push(`${file}: ${name}`);
	}
	if (items.length) text += `\n/// \`packages/constants/src/${file}\`\npub mod ${snake(file.slice(0, -3)).toLowerCase()} {\n${items.join('\n')}\n}\n`;
}
text += '\n// Tables with another shape, carried over by hand where they are needed:\n' + skipped.map(s => `// ${s}\n`).join('');
fs.writeFileSync(out + 'constants.rs', text);

// Texts: `const NAME_DESCRIPTOR = msg({message: '...', ...})`
const texts = file => Object.fromEntries([...fs.readFileSync(path.join(src, 'fluxer_app/src/features', file), 'utf8')
	.matchAll(/const (\w+?)(?:_DESCRIPTOR)? = msg\(\{\s*message:\s*('(?:[^'\\]|\\.)*'|"(?:[^"\\]|\\.)*"|`(?:[^`\\]|\\.)*`)/g)].map(m => [m[1], (0, eval)(m[2])]));
fs.writeFileSync(out + 'texts.rs', head('features/i18n/utils/CommonMessageDescriptors.ts') + '//! Texts used in many places. With values in them: `tr!(texts::X, name = value)`.\n\n'
	+ Object.entries(texts('i18n/utils/CommonMessageDescriptors.ts')).map(([n, t]) => `pub const ${n}: &str = ${str(t)};\n`).join(''));

const file = 'permissions/utils/PermissionLabelDescriptors.ts', labels = {...texts('i18n/utils/CommonMessageDescriptors.ts'), ...texts(file)}, body = fs.readFileSync(path.join(src, 'fluxer_app/src/features', file), 'utf8');
for (const m of body.matchAll(/import \{([^}]*)\} from '@app\/features\/([^']+)'/g)) if (/DESCRIPTOR/.test(m[1])) Object.assign(labels, texts(m[2] + '.ts'));
const fill = t => t.replace('{everyoneMention}', '@everyone').replace('{hereMention}', '@here').replace('{rolesMention}', '@roles');
const table = name => { const part = new RegExp(`const ${name}[^=]*= new Map[^(]*\\(\\[([\\s\\S]*?)\\n\\]\\);`).exec(body)[1];
	return [...part.matchAll(/(?:ThreadPermissionFlags|Permissions)\.(\w+),\s*(?:\{\.\.\.)?(\w+?)_DESCRIPTOR\b/g)].map(([, bit, d]) => { if (labels[d] === undefined) throw Error(`no text ${d}`); return `        Permissions::${bit} => ${str(fill(labels[d]))},\n`; }).join(''); };
const fn = (name, doc, t) => `\n/// ${doc}\npub fn ${name}(permission: Permissions) -> Option<&'static str> {\n    Some(match permission {\n${table(t)}        _ => return None,\n    })\n}\n`;
fs.writeFileSync(out + 'permission_texts.rs', head('features/' + file) + '\nuse crate::Permissions;\n'
	+ fn('title', 'What a permission is called.', 'PERMISSION_TITLE_DESCRIPTORS') + fn('description', 'What it allows, in a role.', 'PERMISSION_DESCRIPTION_DESCRIPTORS')
	+ fn('channel_title', 'Its name in a channel, where that differs.', 'CHANNEL_PERMISSION_TITLE_OVERRIDES') + fn('channel_description', 'What it allows in a channel, where that differs.', 'CHANNEL_PERMISSION_DESCRIPTION_OVERRIDES'));
