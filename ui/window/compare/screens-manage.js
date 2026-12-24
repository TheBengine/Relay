// What the settings windows do, not only how they open: each screen saves, makes, moves or removes something, and what
// the window asks of Relay is written to $REQ_LOG. scripts/compare-live.sh manage/ draws them in the present window and
// in the Rust one, each on a fresh server, and compares the pictures and the requests.
const fs = require('fs');
const {screens: base, helpers: h} = require('./screens.js');
const {flx, wait, clean, guild, right, pick, item, guildSettings, channelSettings} = h;
const S = {}; exports.screens = S;
const DIALOG = '[role=dialog]:visible,[role=alertdialog]:visible';
const box = p => p.locator(DIALOG).last();
const has = (p, part) => p.locator(`[data-flx*="${part}"]:visible`);
const save = async p => { await has(p, 'settings-modal-header.button.save').click(); await wait(p, 1200); };
const yes = async p => { await has(p, 'app.confirm-modal.button.primary-click').last().click(); await wait(p, 1200); };
const named = (p, t) => box(p).getByText(t, {exact: true}).last();
const role = async (p, n) => { await guildSettings(p, 'roles'); await named(p, n).click(); await wait(p, 600); };
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAoAAAAKCAYAAACNMs+9AAAAFUlEQVR42mP8z8BQz0AEYBxVSF+FABJADveWkH6oAAAAAElFTkSuQmCC', 'base64');

const listened = new WeakSet();
const tell = line => process.env.REQ_LOG && fs.appendFileSync(process.env.REQ_LOG, line + '\n');
const sorted = t => { try { return JSON.stringify(JSON.parse(t), (k, v) => v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a < b ? -1 : 1)) : v); } catch { return t; } };
const listen = p => {
	if (listened.has(p)) return; listened.add(p);
	p.on('request', r => {
		if (r.method() === 'GET' || !/\/api\/v1\//.test(r.url()) || /typing|\/ack|@me\/settings|members-search/.test(r.url())) return;
		const seen = {}, id = x => x.replace(/\d{15,}/g, i => '#' + (seen[i] ??= Object.keys(seen).length + 1));
		tell('  ' + id(`${r.method()} ${new URL(r.url()).pathname} ${sorted(r.postData() || '').replace(/base64,[\w+/=]+/g, 'base64,…').replace(/"image":"[^"]+"/g, '"image":"…"').replace(/{"avatar":null,"name":"\w+ \w+"/, '{"avatar":null,"name":"(any)"')}`));
	});
};
const add = (name, run) => { S['manage/' + name] = async (p, x) => { listen(p); tell(name); await run(p, x); }; };

S['manage/accepted'] = (p, x) => base['start/encryption-accepted'](p, x);
add('community-name', async p => { await guildSettings(p, 'overview'); await box(p).locator('input[type=text]').first().fill('The Commons 2'); await save(p); });
add('community-icon', async p => { await guildSettings(p, 'overview'); await has(p, 'guild-icon-upload-field.button.pick-file').first().click(); await wait(p, 700); const [c] = await Promise.all([p.waitForEvent('filechooser'), has(p, 'asset-source-modal.card.pick-upload').click()]); await c.setFiles({name: 'red.png', mimeType: 'image/png', buffer: PNG}); await wait(p, 1500); });
add('community-icon-saved', async p => { await S['manage/community-icon'](p); await has(p, 'image-crop-modal.button.save').click(); await wait(p, 1500); if (await has(p, 'settings-modal-header.button.save').count()) await save(p); });
add('community-reset', async p => { await guildSettings(p, 'overview'); await box(p).locator('input[type=text]').first().fill('Another name'); await wait(p); await has(p, 'settings-modal-header.button.reset').click(); await wait(p, 700); });
add('role-new', async p => { await guildSettings(p, 'roles'); await has(p, 'sidebar-content.button.create-role').click(); await wait(p, 1200); });
add('role-saved', async p => { await role(p, 'Builder'); await has(p, 'guild-roles-tab.input.text').fill('Maker'); await box(p).getByRole('switch').nth(2).click(); await wait(p); await save(p); });
add('role-colour', async p => { await role(p, 'Maker'); await box(p).getByLabel('Colour value').fill('#ff8800'); await p.keyboard.press('Tab'); await wait(p); await save(p); });
add('role-search', async p => { await role(p, 'Maker'); await box(p).getByPlaceholder('Search permissions').fill('invite'); await wait(p, 600); });
add('role-cleared', async p => { await role(p, 'Maker'); await has(p, 'guild-roles-tab.button.clear-permissions').click(); await wait(p, 600); });
add('role-dense', async p => { await role(p, 'Maker'); await box(p).getByRole('button', {name: 'Switch to dense layout'}).click(); await wait(p); await box(p).getByRole('button', {name: 'Switch to two columns'}).click(); await wait(p, 600); });
add('role-deleted', async p => { await role(p, 'Maker'); await has(p, 'guild-roles-tab.button.delete-role').click(); await wait(p); await yes(p); });
add('emoji-search', async p => { await guildSettings(p, 'emoji'); await box(p).getByPlaceholder('Search emojis').fill('zzz'); await wait(p, 600); });
add('emoji-renamed', async p => { await guildSettings(p, 'emoji'); await has(p, 'idle-button.start-edit').first().click(); await wait(p); await p.keyboard.press('Control+a'); await p.keyboard.type('relay_love'); await p.keyboard.press('Enter'); await wait(p, 1200); });
add('emoji-new', base['community-settings/emoji-upload']);
add('emoji-deleted', async p => { await guildSettings(p, 'emoji'); await has(p, 'emoji-list-item.delete-button').first().click(); await wait(p); await yes(p); });
add('webhook-new', async p => { await channelSettings(p, 'planning', 'webhooks'); await has(p, 'channel-webhooks-tab.button.create-quick').first().click(); await wait(p, 1500); });
add('webhook-renamed', async p => { await guildSettings(p, 'webhooks'); await box(p).getByRole('button', {name: /Builder bot/}).click(); await wait(p, 700); await has(p, 'webhook-list-item.input.set-current-name').first().fill('Builder two'); await wait(p); await save(p); });
add('webhook-deleted', async p => { await guildSettings(p, 'webhooks'); await box(p).getByRole('button', {name: /Builder two/}).click(); await wait(p, 700); await has(p, 'webhook-list-item.button.delete').first().click(); await wait(p, 1500); });
add('invite-revoked', async p => { await guildSettings(p, 'invites'); await has(p, 'invite-list-item').first().hover(); await wait(p); await p.locator('[data-flx*="revoke-button-hidden"]').first().click({force: true}); await wait(p); if (await has(p, 'confirm-modal.button.primary').count()) await yes(p); await wait(p, 700); });
add('channel-saved', async p => { await channelSettings(p, 'planning', 'overview'); await has(p, 'channel-overview-tab.input.text').first().fill('plans'); await has(p, 'composer-inner.editable').last().click(); await p.keyboard.press('Control+a'); await p.keyboard.type('What we **plan** next'); await wait(p); await save(p); });
add('channel-slowmode', async p => { await channelSettings(p, 'plans', 'overview'); await box(p).getByLabel('Slowmode').last().focus(); await p.keyboard.press('ArrowRight'); await p.keyboard.press('ArrowRight'); await wait(p); await save(p); });
add('permission-saved', async p => { await channelSettings(p, 'plans', 'permissions'); await box(p).getByRole('button', {name: 'Deny'}).nth(1).click(); await box(p).getByRole('button', {name: 'Allow'}).nth(2).click(); await wait(p); await save(p); });
add('permission-add', async p => { await channelSettings(p, 'plans', 'permissions'); await has(p, 'button.set-is-add-override-open').click(); await wait(p, 700); });
add('permission-member', async p => { await S['manage/permission-add'](p); await p.keyboard.type('Mira'); await wait(p, 700); await p.keyboard.press('Enter'); await wait(p, 900); });
add('voice-saved', async p => { await channelSettings(p, 'Lounge', 'overview'); await has(p, 'channel-overview-tab.input.text').first().fill('Living room'); await wait(p); await save(p); });
add('forum-saved', async p => { await channelSettings(p, 'ideas', 'overview'); await has(p, 'forum-overview-form.input.text').first().fill('thoughts'); await has(p, 'forum-overview-form.textarea').first().fill('Be kind'); await box(p).getByRole('radiogroup', {name: 'Default sort order'}).getByRole('radio').last().click(); await wait(p); await save(p); });
add('category-saved', async p => { await guild(p); await right(p, item(p, 'Projects')); await pick(p, 'Edit category'); await has(p, 'overview-tab.input.text').first().fill('Work'); await wait(p); await save(p); });
add('member-banned', async p => { await clean(p); await guild(p); await guildSettings(p, 'members'); await p.getByRole('button', {name: 'Member actions for Troll'}).click(); await wait(p); await pick(p, /^Ban/); await box(p).getByRole('button', {name: /^Ban/}).last().click(); await wait(p, 1200); });
add('bans', p => guildSettings(p, 'bans'));
add('ban-details', async p => { await guildSettings(p, 'bans'); await has(p, 'user-list-item.more-button').first().click(); await wait(p, 700); });
add('ban-lifted', async p => { await S['manage/ban-details'](p); await pick(p, /unban|revoke|lift/i); if (await has(p, 'confirm-modal.button.primary').count()) await yes(p); await wait(p, 700); });
add('audit-filter', async p => { await guildSettings(p, 'audit_log'); await box(p).getByRole('combobox').first().click(); await wait(p, 600); });
add('audit-changed', p => guildSettings(p, 'audit_log'));
add('channel-deleted', async p => { await channelSettings(p, 'plans', 'overview'); await box(p).getByText('Delete channel').first().click(); await wait(p, 700); await box(p).getByRole('button', {name: /^Delete/}).last().click(); await wait(p, 1200); });
