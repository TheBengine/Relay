// What the saved screens do not have of friends, direct messages and groups: writing beside each other, a blocked
// person, and a group whose messages load. There is no reference of them: scripts/compare-live.sh draws them in the
// present window and in the Rust one, one after the other. `people/` needs Mira's window,
// `react/` is reactions and who voted, in the community; `crew/` the Friends service.
const {helpers: h} = require('./screens.js');
const account = require('./screens-account.js').screens;
const {channel, flx, wait, home, right, pick, message, editor, type, openDm, dmItem} = h;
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

const reaction = (p, n = 0) => flx(p, 'channel.message-reactions.message-reaction-item.reaction-button.click').nth(n);
// Relay has no list of who reacted or voted yet, so both windows are given the same two people.
const PEOPLE = [['1585384000000000001', 'Mira'], ['1585384000000000002', 'Jonas']].map(([id, name]) => ({id, username: name.toLowerCase(), discriminator: '0000', global_name: name, avatar: null, flags: 0}));
const given = p => Promise.all([p.route(/\/reactions\/[^/]+\/users/, r => r.fulfill({json: {items: PEOPLE, has_more: false, next_after: null}})), p.route(/\/polls\/\d+\/answers\/\d+/, r => r.fulfill({json: {users: PEOPLE}}))]);
const reactors = async p => { await given(p); await channel(p, 'general'); await reaction(p).hover(); await wait(p, 1200); await p.getByText('Click to view all reactions').last().click(); await wait(p, 900); };
S['react/row'] = async p => { await channel(p, 'general'); };
S['react/hover'] = async p => { await channel(p, 'general'); await reaction(p).hover(); await wait(p, 1500); };
S['react/removed'] = async p => { await channel(p, 'general'); await reaction(p).click(); await wait(p, 1200); await p.mouse.move(5, 5); await wait(p, 600); };
S['react/added'] = async p => { await channel(p, 'general'); await reaction(p).click(); await wait(p, 1200); await p.mouse.move(5, 5); await wait(p, 600); };
S['react/picker'] = async p => { await channel(p, 'general'); await flx(p, 'channel.message-reactions.add-reaction-button').first().click(); await wait(p, 1500); };
S['react/picked'] = async p => { await S['react/picker'](p); await p.keyboard.type('tada'); await wait(p, 900); await p.keyboard.press('Enter'); await wait(p, 1500); await p.mouse.move(5, 5); await wait(p, 600); };
S['react/hover-named'] = async p => { await given(p); await S['react/hover'](p); };
S['react/window'] = reactors;
S['react/window-second'] = async p => { await reactors(p); await flx(p, 'app.message-reactions-content.count-filter-button.filter-button.select').nth(1).click(); await wait(p, 900); };
S['react/window-menu'] = async p => { await reactors(p); await right(p, flx(p, 'app.message-reactions-content.count-filter-button.filter-button.select').first()); };
S['react/window-removed'] = async p => { await reactors(p); await flx(p, 'app.message-reactions-content.count-filter-button.filter-button.select').nth(1).click(); await wait(p, 900); await flx(p, 'app.message-reactions-content.reactor-list-item.remove-reaction-button').last().click(); await wait(p, 1200); };
S['react/voters'] = async p => { await given(p); await require('./screens.js').screens['messages/poll-vote'](p); await flx(p, 'channel.poll.votes-button.open-voters').first().click(); await wait(p, 1000); };
S['react/voters-none'] = async p => { await given(p); await channel(p, 'general'); await flx(p, 'channel.poll.votes-button.open-voters').first().click(); await wait(p, 900); await flx(p, 'app.message-reactions-content.count-filter-button.filter-button.select').last().click(); await wait(p, 700); };
