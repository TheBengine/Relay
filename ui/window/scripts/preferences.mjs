#!/usr/bin/env -S node --experimental-transform-types --no-warnings
// scripts/preferences.mjs: writes the message that the synced preferences travel in, as Rust, from the descriptor in
// packages/schema/src/gen/fluxer/user/preferences/v1/*_pb.ts:
//   crates/host/src/synced/generated/preferences.rs   structs with their encoder and decoder
//   crates/host/fixtures/preferences.json             messages encoded by protobuf-es itself, which the tests compare with
// Needs protobuf-es, which is not in the kit: `npm pack @bufbuild/protobuf@2.17.0`, unpack it, PROTOBUF=<its folder "package">.
import fs from 'node:fs'; import path from 'node:path'; import {registerHooks} from 'node:module'; import {pathToFileURL} from 'node:url';
const home = process.env.RW_HOME ?? '/tmp/rw/kit', lib = process.env.PROTOBUF ?? path.join(home, 'libs/@bufbuild/protobuf');
if (!fs.existsSync(lib)) throw Error(`no protobuf-es in ${lib}; see the head of this script`);
const gen = path.join(home, 'src/packages/schema/src/gen/fluxer/user/preferences/v1');
registerHooks({resolve(name, context, next) {
	const at = (file, format) => ({url: pathToFileURL(file).href, format, shortCircuit: true});
	if (name === '@bufbuild/protobuf') return at(path.join(lib, 'dist/esm/index.js'), 'module');
	if (name === '@bufbuild/protobuf/codegenv2') return at(path.join(lib, 'dist/esm/codegenv2/index.js'), 'module');
	if (/^\.\/\w+_pb$/.test(name)) return at(path.join(gen, name + '.ts'), 'module-typescript');
	return next(name, context);
}});
const {ScalarType, create, toBinary} = await import('@bufbuild/protobuf');
const {SyncedPreferencesSchema: root} = await import('./preferences_pb');

const scalars = {[ScalarType.DOUBLE]: 'f64', [ScalarType.BOOL]: 'bool', [ScalarType.INT32]: 'i32', [ScalarType.UINT32]: 'u32', [ScalarType.INT64]: 'i64', [ScalarType.FIXED64]: 'u64', [ScalarType.STRING]: 'Str'};
const scalar = s => { if (!scalars[s]) throw Error(`no Rust type for ${ScalarType[s]}`); return scalars[s]; };
const SCREAM = name => name.replace(/([a-z0-9])([A-Z])/g, '$1_$2').toUpperCase();
// MentionFrecencyState.Entry -> MentionFrecencyStateEntry
const called = desc => (desc.parent ? called(desc.parent) : '') + desc.name;
const messages = [], enums = [], seen = new Set();
const visit = desc => { if (seen.has(desc)) return; seen.add(desc); messages.push(desc);
	for (const f of desc.fields) { if (f.oneof) throw Error('a oneof'); if (f.message) visit(f.message); if (f.enum && !seen.has(f.enum)) { seen.add(f.enum); enums.push(f.enum); } } };
visit(root);
const one = f => f.message ? called(f.message) : f.enum ? called(f.enum) : scalar(f.scalar);
const shared = (desc, f) => desc === root && f.fieldKind === 'message';
const optional = f => f.fieldKind === 'message' || f.presence !== 2;
const type = (desc, f) => { switch (f.fieldKind) {
	case 'list': return `Vec<${one(f)}>`;
	case 'map': if (f.mapKey !== ScalarType.STRING) throw Error('a map whose keys are no texts'); return `IndexMap<Str, ${one(f)}>`;
	default: return shared(desc, f) ? `Option<Rc<${one(f)}>>` : optional(f) ? `Option<${one(f)}>` : one(f); } };
const write = (desc, f) => { const at = `${f.number}, &self.${f.name}`; switch (f.fieldKind) {
	case 'list': if (!f.message && f.scalar !== ScalarType.STRING && !f.packed) throw Error('a list that is not packed'); return f.message ? `messages(${at})` : `list(${at})`;
	case 'map': return f.message ? `message_map(${at})` : `map(${at})`;
	case 'message': return `message(${f.number}, self.${f.name}.${shared(desc, f) ? 'as_deref' : 'as_ref'}())`;
	default: return optional(f) ? `optional(${at})` : `implicit(${at})`; } };
const read = (desc, f) => { const at = `self.${f.name}`; switch (f.fieldKind) {
	case 'list': return f.message ? `from.messages(&mut ${at})?` : `from.list(wire, &mut ${at})?`;
	case 'map': return f.message ? `from.message_map(&mut ${at})?` : `from.map(&mut ${at})?`;
	case 'message': return shared(desc, f) ? `from.message(Rc::make_mut(${at}.get_or_insert_default()))?` : `from.message(${at}.get_or_insert_default())?`;
	default: return optional(f) ? `${at} = Some(from.scalar()?)` : `${at} = from.scalar()?`; } };

let out = `// SPDX-License-Identifier: AGPL-3.0-or-later
// Written by scripts/preferences.mjs from packages/schema/src/gen/fluxer/user/preferences/v1. Do not edit.

//! The preferences message. \`Option\` is a value that may be missing; the others are left out while they are zero or empty.
//! Make one with \`PrivacyPreferences { show_active_now: Some(true), ..Default::default() }\`.

use super::proto::{Message, Reader, Result, Unknown, Writer};
use super::Field;
use base::Str;
use indexmap::IndexMap;
use std::rc::Rc;
`;
for (const e of enums) out += `
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ${called(e)}(pub i32);
super::proto::open_enum!(${called(e)});
impl ${called(e)} {
${e.values.map(v => `    pub const ${v.localName}: Self = Self(${v.number});\n`).join('')}}
`;
for (const m of messages) out += `
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ${called(m)} {
${m.fields.map(f => `    pub ${f.name}: ${type(m, f)},\n`).join('')}    pub unknown: Unknown,
}
impl Message for ${called(m)} {
    fn write(&self, to: &mut Writer) {
${m.fields.concat().sort((a, b) => a.number - b.number).map(f => `        to.${write(m, f)};\n`).join('')}        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
${m.fields.map(f => `            ${f.number} => ${read(m, f)},\n`).join('')}            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}
`;
out += `
/// Number and name of every field, as the source has them.
pub const FIELDS: &[(u32, &str)] = &[
${root.fields.map(f => `    (${f.number}, "${f.localName}"),\n`).join('')}];

/// The fields that a store can live in.
pub mod field {
    use super::*;
${root.fields.filter(f => f.message).map(f => `    pub const ${SCREAM(f.localName)}: Field<${called(f.message)}> =
        Field { number: ${f.number}, name: "${f.localName}", get: |all| all.${f.name}.clone(), set: |all, value| all.${f.name} = Some(value) };
`).join('')}}
`;
const here = p => new URL(p, import.meta.url).pathname;
fs.writeFileSync(here('../crates/host/src/synced/generated/preferences.rs'), out);

// Messages for the tests. "full" sets everything that there is, in every way that a kind of value can look.
const init = (desc, n) => Object.fromEntries(desc.fields.map((f, i) => { const k = n + i;
	const value = j => f.message ? init(f.message, k + j + 1) : f.enum ? f.enum.values[(k + j) % f.enum.values.length].number : {
		[ScalarType.DOUBLE]: [0.1, -0, 1e300, 0, 42][(k + j) % 5], [ScalarType.BOOL]: (k + j) % 3 !== 0, [ScalarType.INT32]: [-1, 0, 300, -2147483648][(k + j) % 4],
		[ScalarType.UINT32]: [4294967295, 0, 127, 128][(k + j) % 4], [ScalarType.INT64]: [1767225600000n, -5n, 0n][(k + j) % 3], [ScalarType.FIXED64]: 1234567890123456789n + BigInt(k + j),
		[ScalarType.STRING]: ['', 'æ🎉', 'plain', 'x'.repeat(200)][(k + j) % 4]}[f.scalar];
	return [f.localName, f.fieldKind === 'list' ? [value(0), value(1), value(2)] : f.fieldKind === 'map' ? Object.fromEntries(['unicode:😀', '1234567890123456789', '12', '7', ''].map((key, j) => [key, value(j)])) : value(0)];
}));
const hex = bytes => Buffer.from(bytes).toString('hex'), encode = value => hex(toBinary(root, create(root, value)));
// `create` does not take them over.
const strange = create(root, {privacy: {disableStreamPreviews: true}});
strange.privacy.$unknown = [{no: 900, wireType: 2, data: new Uint8Array([2, 104, 105])}]; strange.$unknown = [{no: 2000, wireType: 0, data: new Uint8Array([150, 1])}];
const cases = {
	empty: encode({}),
	full: encode(init(root, 0)), full_1: encode(init(root, 1)), full_2: encode(init(root, 2)), full_3: encode(init(root, 3)),
	privacy: encode({privacy: {disableStreamPreviews: true, showActiveNow: false}}),
	present_but_empty: encode({privacy: {}, chatInput: {}, accessibility: {saturationFactor: 0, customThemeCss: ''}}),
	map_order: encode({sound: {allSoundsDisabled: false, masterVolume: 0.5, disabledSounds: {message: true, 10: false, 9: true, deaf: false}, soundOverrides: {}}}),
	unknown: hex(toBinary(root, strange)),
};
fs.writeFileSync(here('../crates/host/fixtures/preferences.json'), JSON.stringify(cases, null, '\t') + '\n');
console.log(`${messages.length} messages, ${enums.length} enums, ${Object.keys(cases).length} examples`);
