// SPDX-License-Identifier: AGPL-3.0-or-later
// Writes the tables that describe every setting, from the TypeScript they stand in:
//
//     NODE_PATH=$(npm root -g) node scripts/settings_tables.mjs $RW_HOME/src/fluxer_app/src
//
// The results are checked in, so this only runs when the pinned client changes.
import {createRequire} from 'node:module';
import fs from 'node:fs';
import path from 'node:path';

const ts = createRequire(import.meta.url)('typescript');
const src = path.resolve(process.argv[2]);
const utils = path.join(src, 'features/user/components/settings_utils');
const out = path.join(import.meta.dirname, '../crates/state/src/user/settings_utils');

// `isVisible`, by its text. What is left out of the window (premium, Electron, phones) is not written at all.
const NEVER = null, ALWAYS = 'None';
const VISIBLE = {
	shouldShowClaimedAccountSettings: 'Some(should_show_claimed_account_settings)',
	shouldShowEmailAccountSettings: 'Some(should_show_email_account_settings)',
	shouldShowRecoveryKitSettings: 'Some(should_show_recovery_kit_settings)',
	shouldShowFriendSettings: 'Some(should_show_friend_settings)',
	shouldShowDirectMessageSettings: 'Some(should_show_direct_message_settings)',
	shouldShowFriendsAndDirectMessageSettings: 'Some(should_show_friends_and_direct_message_settings)',
	shouldShowHdrSettings: ALWAYS,
	'() => !MobileLayout.enabled': ALWAYS,
	'() => !Platform.isElectron && !Platform.isPWA': ALWAYS,
	'() => Routes.help() != null': 'Some(has_help_center)',
	'() => isNativeWindows()': 'Some(is_native_windows)',
	isDesktop: NEVER,
	shouldShowAppZoomLevel: NEVER,
	'() => isDesktop() && !isNativeMacOS(getNativePlatformSync())': NEVER,
	"() => isDesktop() && getElectronAPI()?.platform !== 'darwin'": NEVER,
	"() => isDesktop() && getElectronAPI()?.platform === 'linux'": NEVER,
	'() => isDesktop() && getElectronAPI()?.setDesktopDisableModuleUpdates != null': NEVER,
	'() => shouldShowPremiumFeatures()': NEVER,
	'() => showsOperatorPassLabsSettings(Users.currentUser, OperatorPassHoldings.passes)': NEVER,
	'() => showsOperatorPassWallSettings(Users.currentUser, OperatorPassHoldings.passes)': NEVER,
};
// Tabs that the window does not have; and what RelayHidden.ts takes out of the others.
const NO_TABS = ['plutonium', 'subscriptions', 'operator_pass', 'gift_inventory', 'payments', 'linked_accounts', 'authorized_apps', 'applications', 'client_developer_settings', 'component_gallery', 'embed_debugger'];
const hidden = fs.readFileSync(path.join(src, 'relay/settings/RelayHidden.ts'), 'utf8');
const [HIDDEN_SECTIONS, HIDDEN_SETTINGS, HIDDEN_PREFIXES] = ['HIDDEN_SECTIONS', 'HIDDEN_SETTINGS', 'HIDDEN_PREFIXES'].map((name) => [
	...hidden.slice(hidden.indexOf('[', hidden.indexOf(`const ${name}`))).split(']')[0].replace(/\/\/.*/g, '').matchAll(/'([^']+)'/g),
].map((one) => one[1]));

// The window speaks British English, as the present one does.
const british = new Map();
const catalogue = fs.readFileSync(path.join(src, 'features/i18n/locales/en-GB/messages.po'), 'utf8');
const joined = (lines) => [...lines.matchAll(/^(?:msgid |msgstr )?(".*")$/gm)].map((line) => JSON.parse(line[1])).join('');
for (const [, id, said] of catalogue.matchAll(/^(msgid .*\n(?:".*"\n)*)(msgstr .*\n(?:".*"\n)*)/gm)) if (joined(said)) british.set(joined(id), joined(said));

const files = new Map();
function open(file) {
	if (!files.has(file)) {
		const tree = ts.createSourceFile(file, fs.readFileSync(file, 'utf8'), ts.ScriptTarget.Latest, true, file.endsWith('x') ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
		const names = new Map();
		for (const node of tree.statements) {
			if (ts.isImportDeclaration(node) && node.importClause?.namedBindings?.elements) {
				for (const one of node.importClause.namedBindings.elements) names.set(one.name.text, {from: node.moduleSpecifier.text, name: (one.propertyName ?? one.name).text});
			} else if (ts.isExportDeclaration(node) && node.moduleSpecifier && node.exportClause?.elements) {
				for (const one of node.exportClause.elements) names.set(one.name.text, {from: node.moduleSpecifier.text, name: (one.propertyName ?? one.name).text});
			} else if (ts.isVariableStatement(node)) {
				for (const one of node.declarationList.declarations) names.set(one.name.getText(), {node: one.initializer});
			}
		}
		files.set(file, {file, names});
	}
	return files.get(file);
}
function find(module) {
	const base = path.join(src, module.replace(/^@app\//, ''));
	const found = [base + '.ts', base + '.tsx'].find((file) => fs.existsSync(file));
	if (!found) throw new Error(`no ${module}`);
	return open(found);
}
function look(file, name) {
	const known = file.names.get(name);
	if (!known) throw new Error(`${name} is not in ${file.file}`);
	return known.from ? look(find(known.from), known.name) : [file, known.node];
}
const bare = (node) => (ts.isSatisfiesExpression(node) || ts.isAsExpression(node) || ts.isNonNullExpression(node) || ts.isParenthesizedExpression(node) ? bare(node.expression) : node);

function text(file, node) {
	node = bare(node);
	if (ts.isStringLiteralLike(node)) return british.get(node.text) ?? node.text;
	if (/^(PREMIUM_PRODUCT|getPremiumProduct)/.test(node.getText())) return null; // a word to search by, of what is left out
	if (ts.isIdentifier(node)) return text(...look(file, node.text));
	if (ts.isBinaryExpression(node)) return text(file, node.left) + text(file, node.right);
	if (ts.isObjectLiteralExpression(node)) return text(file, node.properties.find((one) => one.name.text === 'message').initializer);
	const said = node.getText();
	if (said.startsWith('msg(')) return text(file, node.arguments[0]);
	if (said === 'getPermissionTitleDescriptor(Permissions.MANAGE_MESSAGES)') return 'Manage messages';
	throw new Error(`text of ${said} in ${file.file}`);
}
const quote = (value) => JSON.stringify(value).replace(/\\u([0-9a-f]{4})/g, '\\u{$1}');

function row(file, node, kind) {
	const got = {};
	for (const one of node.properties) got[one.name.text] = one.initializer ?? one.name;
	const [id, tab] = [text(file, got.id), text(file, got.tabType)];
	const section = kind === 'Section' ? id : got.sectionId && text(file, got.sectionId);
	if (NO_TABS.includes(tab) || HIDDEN_SECTIONS.includes(`${tab}/${section}`)) return null;
	if (kind === 'Setting' && (HIDDEN_SETTINGS.includes(id) || HIDDEN_PREFIXES.some((prefix) => id.startsWith(prefix)))) return null;
	const option = (name) => (got[name] ? `Some(${quote(text(file, got[name]))})` : 'None');
	const list = (name) => (got[name] ? `&[${bare(got[name]).elements.map((one) => text(file, one)).filter((one) => one !== null).map(quote).join(', ')}]` : '&[]');
	let visible = ALWAYS;
	if (got.isVisible) {
		const said = got.isVisible.getText();
		if (!(said in VISIBLE)) throw new Error(`isVisible: ${said}`);
		visible = VISIBLE[said];
		if (visible === NEVER) return null;
	}
	const parts = [`id: ${quote(id)}`, `tab: ${quote(tab)}`];
	if (kind === 'Setting') parts.push(`source_tab: ${option('sourceTabType')}`, `section: ${option('sectionId')}`, `source_section: ${option('sourceSectionId')}`);
	parts.push(`label: ${quote(text(file, got.label))}`, `description: ${option('description')}`, `keywords: ${list('keywords')}`);
	if (kind === 'Section') parts.push(`is_advanced: ${got.isAdvanced.getText()}`);
	parts.push(`audience: ${got.audience ? `Some(Audience::${{primary: 'Primary', advanced: 'Advanced', developer: 'Developer'}[text(file, got.audience)]})` : 'None'}`);
	parts.push(`tags: ${list('tags')}`, `added_at: ${option('addedAt')}`, `badges: ${list('badges')}`, `is_visible: ${visible}`);
	const known = ['id', 'tabType', 'sourceTabType', 'sectionId', 'sourceSectionId', 'label', 'description', 'keywords', 'isAdvanced', 'audience', 'tags', 'addedAt', 'badges', 'isVisible'];
	for (const name of Object.keys(got)) if (!known.includes(name)) throw new Error(`what is ${name}?`);
	return `\t${kind} { ${parts.join(', ')} },`.replace('\t', '    ');
}

function write(folder, kind, order) {
	fs.mkdirSync(path.join(out, folder), {recursive: true});
	const modules = [];
	for (const [name, list] of order) {
		const file = open(path.join(utils, folder, name + '.ts'));
		const rows = bare(look(file, list)[1]).elements.map((one) => row(file, ts.isIdentifier(one) ? bare(look(file, one.text)[1]) : bare(one), kind)).filter(Boolean);
		if (!rows.length) continue;
		const module = name.replace(/(?<!^)([A-Z])/g, '_$1').toLowerCase();
		const uses = [...new Set(rows.join('\n').match(/is_visible: Some\((\w+)\)/g) ?? [])].map((one) => one.match(/\((\w+)\)/)[1]).sort();
		const types = rows.some((one) => one.includes('Audience::')) ? `{Audience, ${kind}}` : kind;
		fs.writeFileSync(path.join(out, folder, module + '.rs'), [
			'// SPDX-License-Identifier: AGPL-3.0-or-later',
			`// From fluxer_app/src/features/user/components/settings_utils/${folder}/${name}.ts`,
			'// Written by scripts/settings_tables.mjs. Do not edit.', '',
			...(uses.length ? [`use crate::user::settings_utils::settings_visibility::${uses.length > 1 ? `{${uses.join(', ')}}` : uses[0]};`] : []),
			`use crate::user::settings_utils::settings_metadata::${types};`, '',
			'#[rustfmt::skip]', `pub const ROWS: &[${kind}] = &[`, ...rows, '];', ''].join('\n'));
		modules.push(module);
	}
	fs.writeFileSync(path.join(out, folder, 'mod.rs'), ['// SPDX-License-Identifier: AGPL-3.0-or-later', '// Written by scripts/settings_tables.mjs. Do not edit.', '',
		`use super::settings_metadata::${kind};`, '', ...[...modules].sort().map((one) => `mod ${one};`), '', `pub const ALL: &[&[${kind}]] = &[`, ...modules.map((one) => `    ${one}::ROWS,`), '];', ''].join('\n'));
}
// In the order in which SettingsSectionRegistry.ts and SettingsSearchIndex.ts name them.
const order = (file, list) => {
	const said = fs.readFileSync(path.join(utils, file), 'utf8');
	const names = [...said.slice(said.indexOf(list)).split('];')[0].split('] as const')[0].matchAll(/\.\.\.(\w+)/g)].map((one) => one[1]);
	return names.map((name) => [said.match(new RegExp(`import \\{${name}\\} from '.*/(\\w+)'`))[1], name]);
};
write('section_registry', 'Section', order('SettingsSectionRegistry.ts', 'const SECTION_REGISTRY = ['));
write('search_index', 'Setting', order('SettingsSearchIndex.ts', 'const ADDITIONAL_SEARCHABLE_ITEMS'));
