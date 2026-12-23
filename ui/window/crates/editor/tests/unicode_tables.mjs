// SPDX-License-Identifier: AGPL-3.0-or-later
// node unicode_tables.mjs: writes src/composer/unicode_tables.rs, the character classes the composer's patterns name.
import fs from 'node:fs';
import path from 'node:path';

const TABLES = {LETTER: 'L', MARK: 'M', NUMBER: 'N', CONNECTOR: 'Pc', HAN: 'Script=Han', HIRAGANA: 'Script=Hiragana', KATAKANA: 'Script=Katakana',
	EXTENDED_PICTOGRAPHIC: 'Extended_Pictographic', GRAPHEME_EXTEND: 'Grapheme_Extend', EMOJI: 'Emoji'};
let out = `// SPDX-License-Identifier: AGPL-3.0-or-later
// Written by tests/unicode_tables.mjs (Unicode ${process.versions.unicode}).

/// First and last character of each run, ascending.
type Table = &'static [(u32, u32)];\n`;
for (const [name, property] of Object.entries(TABLES)) {
	const pattern = new RegExp(`\\p{${property}}`, 'u'), ranges = [];
	for (let code = 0; code <= 0x10FFFF; code += 1) {
		if (!pattern.test(String.fromCodePoint(code))) continue;
		if (ranges.at(-1)?.[1] === code - 1) ranges.at(-1)[1] = code; else ranges.push([code, code]);
	}
	out += `\n/// \`\\p{${property}}\`\n#[rustfmt::skip]\npub const ${name}: Table = &[\n`;
	let line = '   ';
	for (const [first, last] of ranges) {
		const item = ` (0x${first.toString(16)}, 0x${last.toString(16)}),`;
		if (line.length + item.length > 120) { out += line + '\n'; line = '   '; }
		line += item;
	}
	out += line + '\n];\n';
}
fs.writeFileSync(path.join(import.meta.dirname, '../src/composer/unicode_tables.rs'), out);
