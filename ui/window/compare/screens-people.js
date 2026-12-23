// What the saved screens do not have of friends, direct messages and groups: writing beside each other, a blocked
// person, and a group whose messages load. There is no reference of them: scripts/compare-live.sh draws them in the
// present window and in the Rust one, one after the other. `people/` needs Mira's window, `crew/` the Friends service.
const {helpers: h} = require('./screens.js');
const account = require('./screens-account.js').screens;
const {flx, wait, home, right, pick, message, editor, type, openDm, dmItem} = h;
const S = {}; exports.screens = S;
const box = p => p.locator('[role=dialog]:visible,[role=alertdialog]:visible').last();
const enter = async (p, t) => { await type(p, t, 200); await p.keyboard.press('Enter'); await wait(p, 900); };

S['people/accepted'] = (p, x) => require('./screens.js').screens['start/encryption-accepted'](p, x);
S['people/list-typing'] = async (p, x) => { await home(p); await openDm(x.m, 'Alex'); await type(x.m, 'I am wri', 900); };
S['people/typing'] = async (p, x) => { await openDm(p, 'Mira'); await openDm(x.m, 'Alex'); await type(x.m, 'I am writing this now', 900); };
S['people/received'] = async (p, x) => { await openDm(p, 'Mira'); await openDm(x.m, 'Alex'); await enter(x.m, 'Here I am'); await wait(p, 600); };
S['people/sent'] = async p => { await openDm(p, 'Mira'); await enter(p, 'So am I'); };
S['people/reply'] = async p => { await openDm(p, 'Mira'); await right(p, message(p, 'Here I am')); await pick(p, 'Reply'); };
S['people/message-pinned'] = async p => { await openDm(p, 'Mira'); await right(p, message(p, 'Here I am')); await pick(p, /^Pin/); const b = box(p); if (await b.count()) await b.getByRole('button', {name: /pin/i}).last().click(); await wait(p, 1500); };
S['people/blocked'] = async p => { await home(p); await right(p, dmItem(p, 'Mira')); await pick(p, 'Block'); await box(p).getByRole('button', {name: 'Block'}).last().click(); await wait(p, 1200); };
S['people/blocked-conversation'] = p => openDm(p, 'Mira');
S['people/blocked-list-menu'] = async p => { await home(p); await right(p, dmItem(p, 'Mira')); };
S['people/blocked-friends'] = async p => { await home(p); await p.getByRole('tab', {name: 'All'}).click(); await wait(p); };
S['people/blocked-shown'] = async (p, x) => { await openDm(p, 'Mira'); await openDm(x.m, 'Alex'); await enter(x.m, 'Do you hear me?'); await wait(p, 900); };
S['people/unblocked'] = async p => { await home(p); await right(p, dmItem(p, 'Mira')); await pick(p, 'Unblock'); const b = box(p); if (await b.count()) await b.getByRole('button', {name: 'Unblock'}).last().click(); await wait(p, 1200); await openDm(p, 'Mira'); };

const crew = account['group/conversation'];
S['crew/sign-in'] = async p => { await account['account/relay-account-sign-in'](p); await account['account/signed-in'](p); };
S['crew/loaded'] = crew;
S['crew/sent'] = async p => { await crew(p); await enter(p, 'Hello everyone'); };
S['crew/again'] = async p => { await crew(p); await enter(p, 'Who comes on **Saturday**?'); };
S['crew/message-menu'] = async p => { await crew(p); await right(p, message(p, 'Hello everyone')); };
S['crew/reply'] = async p => { await crew(p); await right(p, message(p, 'Hello everyone')); await pick(p, 'Reply'); await p.keyboard.type('Me'); await p.keyboard.press('Enter'); await wait(p, 900); };
S['crew/renamed'] = async p => { await account['group/edit'](p); await box(p).getByRole('textbox').first().fill('Weekend crew 2'); await box(p).getByRole('button', {name: /^Save/}).click(); await wait(p, 900); await p.locator('[data-flx^="channel.direct-message.dm-list-item."]:visible').filter({hasText: 'Weekend crew'}).first().click(); await wait(p, 1000); };
