// What happens between people: name -> async w => {...}, run in this order by between.js. `w.noor`, `w.mira`, `w.jonas`
// are the windows of three people of the Friends service who do not know each other at the start.
const {helpers: h} = require('./screens.js');
const {flx, wait, clean, home, right, pick, sub, message, editor, type, dmItem} = h;
const S = {}; exports.steps = S;
const box = p => p.locator('[role=dialog]:visible,[role=alertdialog]:visible').last();
const say = async (p, t) => { if (await p.locator('[role=menu]:visible').count()) await clean(p); await type(p, t, 150); await p.keyboard.press('Enter'); await wait(p, 1200); };
const tab = async (p, t) => { await home(p); await p.getByRole('tab', {name: t}).click(); await wait(p, 400); };
const sees = (p, t, ms = 8000) => p.getByText(t).locator('visible=true').first().waitFor({timeout: ms});
const looks = (p, on) => p.evaluate(x => window.__look(x), on);

exports.signIn = async (w, pc) => {
	const p = w[pc]; await flx(p, 'relay.start-screen').first().waitFor({timeout: 30000}); await wait(p, 1500);
	for (let i = 0; i < 4; i++) { await flx(p, 'relay.account-start.continue').click({timeout: 4000}).catch(() => {}); if (await box(p).count()) break; await wait(p, 700); }
	await w.ask('visit?pc=' + pc); await w.ask('visit?pc=' + pc);
	await p.waitForURL(u => u.pathname.startsWith('/channels'), {timeout: 30000}); await wait(p, 2500);
	// Notifications are off until somebody asks for them.
	await h.settings(p, 'notifications'); await p.getByRole('switch').locator('visible=true').first().click(); await wait(p, 700); await clean(p); await looks(p, true);
};
// The conversation from the list, or from the friend's row when they have never written to each other.
const openDm = async (p, n) => {
	await home(p); if (await dmItem(p, n).count()) { await dmItem(p, n).click(); return wait(p, 900); }
	await p.getByRole('tab', {name: 'All'}).click(); await wait(p, 400); await right(p, row(p, n)); await pick(p, /^Message/); await wait(p, 900);
};
const all = (w, f) => Promise.all(w.pcs.map(pc => f(w[pc], pc)));
const request = async (p, name) => { await tab(p, 'Add friend'); await flx(p, 'channel.direct-message.add-friend-form.input.text').fill(name); await flx(p, 'channel.direct-message.add-friend-form.button.submit').click(); await wait(p, 1500); };
const row = (p, name) => flx(p, 'channel.friends.friend-list-item.friend-list-item.open-profile').filter({hasText: name}).first();
const act = (p, name, n) => row(p, name).getByRole('button').nth(n);
const confirm = async (p, t) => { const b = box(p); if (await b.count()) await b.getByRole('button', {name: t}).last().click(); await wait(p, 1200); };
const befriend = async (w, a, b) => { await request(w[a], b); await tab(w[b], /^Pending/); await act(w[b], a, 0).click(); await wait(w[b]); await confirm(w[b], 'Accept'); };
const header = (p, n) => p.locator('[data-flx^="channel.channel-header"]:visible').getByRole('button', {name: n}).first();
const menuOn = async (p, t, item) => { await right(p, message(p, t)); await pick(p, item); };

// ---- friend requests ----
S['friends/start'] = w => all(w, p => tab(p, /^Pending/));
S['friends/request-unknown'] = w => request(w.noor, 'nobody');
S['friends/request-oneself'] = w => request(w.noor, 'noor');
S['friends/request-sent'] = w => request(w.noor, 'mira');
S['friends/request-again'] = w => request(w.noor, 'mira');
S['friends/request-pending'] = w => all(w, p => tab(p, /^Pending/));
S['friends/request-withdrawn'] = async w => { await act(w.noor, 'mira', 0).click(); await wait(w.noor); await confirm(w.noor, /^(Cancel request|Cancel friend request|Withdraw|Yes)/); };
S['friends/request-refused'] = async w => { await request(w.noor, 'mira'); await tab(w.noor, /^Pending/); await act(w.mira, 'noor', 1).click(); await wait(w.mira); await confirm(w.mira, /^(Ignore|Refuse|Decline|Reject)/); };
S['friends/request-accepted'] = async w => { await request(w.noor, 'mira'); await tab(w.noor, 'All'); await act(w.mira, 'noor', 0).click(); await wait(w.mira); await confirm(w.mira, 'Accept'); };
S['friends/request-crossed'] = async w => { await request(w.jonas, 'mira'); await request(w.mira, 'jonas'); await all(w, p => tab(p, 'All')); };
S['friends/three-know-each-other'] = async w => { await befriend(w, 'jonas', 'noor'); await all(w, p => tab(p, 'Online')); };

// ---- direct messages, looked at and not looked at ----
S['dm/opened'] = async w => { await openDm(w.noor, 'mira'); };
S['dm/first-message'] = w => say(w.noor, 'Hello mira');
S['dm/first-seen'] = async w => { await openDm(w.mira, 'noor'); await sees(w.mira, 'Hello mira'); };
S['dm/typing'] = async w => { await type(w.mira, 'I am wri', 900); };
S['dm/answer'] = async w => { await w.mira.keyboard.type('ting'); await w.mira.keyboard.press('Enter'); await sees(w.noor, 'I am writing'); };
S['dm/not-looking'] = async w => { await looks(w.mira, false); await say(w.noor, 'Are you there?'); };
S['dm/not-looking-second'] = w => say(w.noor, 'Really?');
S['dm/looks-again'] = async w => { await looks(w.mira, true); await wait(w.mira, 1200); };
S['dm/elsewhere'] = async w => { await tab(w.mira, 'Online'); await say(w.noor, 'One'); await say(w.noor, 'Two **bold** :smile:'); };
S['dm/elsewhere-not-looking'] = async w => { await looks(w.mira, false); await say(w.noor, 'Three'); };
S['dm/marked-read'] = async w => { await looks(w.mira, true); await right(w.mira, dmItem(w.mira, 'noor')); await pick(w.mira, /^Mark as read/); };
S['dm/muted'] = async w => { await right(w.mira, dmItem(w.mira, 'noor')); await sub(w.mira, /^Mute/); await pick(w.mira, /^Until/); await looks(w.mira, false); await say(w.noor, 'Quiet'); await looks(w.mira, true); };
S['dm/unmuted'] = async w => { await clean(w.mira); await right(w.mira, dmItem(w.mira, 'noor')); await pick(w.mira, /^Unmute/); await say(w.noor, 'Loud'); };
S['dm/new-messages-bar'] = w => openDm(w.mira, 'noor');

// ---- one writes, the other sees ----
S['message/edited'] = async w => { await say(w.noor, 'Seven o clok'); await menuOn(w.noor, 'Seven o clok', /^Edit message/); await w.noor.keyboard.press('Control+A'); await w.noor.keyboard.type('Seven o clock'); await w.noor.keyboard.press('Enter'); await sees(w.mira, 'Seven o clock'); };
S['message/edited-last'] = async w => { await editor(w.noor).click(); await w.noor.keyboard.press('ArrowUp'); await wait(w.noor, 500); await w.noor.keyboard.type(' sharp'); await w.noor.keyboard.press('Enter'); await sees(w.mira, 'Seven o clock sharp'); };
S['message/replied'] = async w => { await menuOn(w.mira, 'Seven o clock', 'Reply'); await w.mira.keyboard.type('Fine'); await w.mira.keyboard.press('Enter'); await sees(w.noor, 'Fine'); };
S['message/deleted'] = async w => { await say(w.noor, 'Oh no'); await sees(w.mira, 'Oh no'); await menuOn(w.noor, 'Oh no', /^Delete message/); await confirm(w.noor, /^Delete/); };
S['message/answered-deleted'] = async w => { await right(w.noor, w.noor.locator('[data-message-id]:visible').filter({hasText: 'Seven o clock sharp'}).first()); await pick(w.noor, /^Delete message/); await confirm(w.noor, /^Delete/); };
// A hand rests on the reaction before it presses; the present window ignores a press without that.
const press = async (p, at) => { await at.hover(); await wait(p, 700); await at.click(); };
S['message/reacted'] = async w => { await say(w.noor, 'Cake?'); await sees(w.mira, 'Cake?'); await say(w.mira, '+:thumbsup:'); };
S['message/reacted-too'] = async w => { await press(w.noor, flx(w.noor, 'channel.message-reactions.message-reaction-item.reaction-button.click').last()); await wait(w.noor, 900); };
S['message/reaction-gone'] = async w => { await press(w.mira, flx(w.mira, 'channel.message-reactions.message-reaction-item.reaction-button.click').last()); await wait(w.mira, 900); };
S['message/pinned'] = async w => { await menuOn(w.noor, 'Cake?', /^Pin/); await confirm(w.noor, /pin/i); };
S['message/pins-list'] = async w => { await w.mira.getByRole('button', {name: 'Pinned messages'}).first().click(); await wait(w.mira, 900); };
S['message/unpinned'] = async w => { await menuOn(w.noor, 'Cake?', /^Unpin/); await confirm(w.noor, /(unpin|remove)/i); };
S['message/poll'] = async w => {
	const p = w.noor; await clean(w.mira); await p.getByRole('button', {name: 'Open menu'}).first().click(); await wait(p, 400); await pick(p, 'Create poll');
	await box(p).locator('textarea').first().fill('Beach or forest?'); await box(p).locator("input[aria-label='Answer 1']").fill('Beach'); await box(p).locator("input[aria-label='Answer 2']").fill('Forest');
	await box(p).getByRole('button', {name: 'Post'}).click(); await sees(w.mira, 'Beach or forest?');
};
const vote = async (p, t) => { await message(p, 'Beach or forest?').getByText(t, {exact: true}).click(); await message(p, 'Beach or forest?').getByRole('button', {name: 'Vote', exact: true}).click(); await wait(p, 1200); };
S['message/voted'] = w => vote(w.mira, 'Forest');
S['message/voted-both'] = w => vote(w.noor, 'Forest');

// ---- blocking while the conversation is open ----
S['block/blocked'] = async w => { await right(w.mira, dmItem(w.mira, 'noor')); await pick(w.mira, 'Block'); await confirm(w.mira, 'Block'); };
S['block/seen-by-the-other'] = w => home(w.noor);
S['block/friends-lists'] = w => all(w, p => tab(p, 'All'));
S['block/unblocked'] = async w => { await right(w.mira, dmItem(w.mira, 'noor')); await pick(w.mira, 'Unblock'); await confirm(w.mira, 'Unblock'); };
S['block/friends-again'] = async w => { await befriend(w, 'noor', 'mira'); await openDm(w.noor, 'mira'); await openDm(w.mira, 'noor'); await say(w.noor, 'Back again'); };

// ---- groups ----
S['group/made'] = async w => {
	const p = w.noor; await tab(w.mira, 'Online'); await tab(w.jonas, 'Online'); await home(p); await flx(p, 'channel.direct-message.dm-list.dm-create-button.open-create-dm-modal').click(); await wait(p, 700);
	for (const n of ['mira', 'jonas']) await box(p).getByText(n, {exact: true}).first().click(); await wait(p, 300); await box(p).getByRole('button', {name: /^Create/}).last().click(); await wait(p, 2000);
};
S['group/invited'] = async w => { for (const p of [w.mira, w.jonas]) { await flx(p, 'relay.group-invitations.row').first().click(); await wait(p, 900); } };
S['group/accepted'] = async w => { await box(w.mira).getByRole('button', {name: /^(Accept|Join)/}).first().click(); await wait(w.mira, 2000); };
S['group/declined'] = async w => { await box(w.jonas).getByRole('button', {name: /^(Decline|Refuse|Ignore)/}).first().click(); await wait(w.jonas, 1500); };
const crew = async (p, n = /noor|mira|jonas|Trip/) => { await home(p); await p.locator('[data-flx^="channel.direct-message.dm-list-item."]:visible').filter({has: p.locator('[data-flx*="group"]')}).filter({hasText: n}).first().click(); await wait(p, 1200); };
S['group/opened'] = async w => { await crew(w.noor); await crew(w.mira); };
S['group/written'] = async w => { await say(w.noor, 'Who drives?'); await sees(w.mira, 'Who drives?', 20000); };
S['group/renamed'] = async w => { const p = w.noor; await right(p, p.locator('[data-flx^="channel.direct-message.dm-list-item."]:visible').filter({has: p.locator('[data-flx*="group"]')}).first()); await pick(p, /Edit group|Change group|Customise|Customize/); await box(p).getByRole('textbox').first().fill('Trip'); await box(p).getByRole('button', {name: /^Save/}).click(); await wait(p, 1500); };
S['group/added'] = async w => { const p = w.noor; await crew(p); await header(p, /Add friends|Add people|Invite/i).click(); await wait(p, 900); await box(p).getByText('jonas', {exact: true}).first().click(); await wait(p, 300); await box(p).getByRole('button', {name: /^(Add|Invite)/}).last().click(); await wait(p, 1500); };
S['group/added-joins'] = async w => { await clean(w.jonas); await flx(w.jonas, 'relay.group-invitations.row').first().click(); await wait(w.jonas, 900); await box(w.jonas).getByRole('button', {name: /^(Accept|Join)/}).first().click(); await wait(w.jonas, 2000); await crew(w.jonas); };
S['group/mentioned'] = async w => { await tab(w.jonas, 'Online'); await looks(w.jonas, false); await crew(w.noor); await type(w.noor, '@jon', 900); await w.noor.keyboard.press('Tab'); await w.noor.keyboard.type('do you come?'); await w.noor.keyboard.press('Enter'); await wait(w.noor, 1500); };
S['group/two-type'] = async w => { await looks(w.jonas, true); await crew(w.jonas); await crew(w.mira); await type(w.jonas, 'I thi', 300); await type(w.mira, 'So do', 600); };
S['group/removed'] = async w => {
	const p = w.noor; await clean(w.mira); const m = p.locator('[data-flx^="channel.member-list"]:visible,[data-flx^="channel.channel-members"]:visible').getByRole('button', {name: /jonas/i}).first();
	if (!await m.count()) { await header(p, /members/i).click(); await wait(p, 900); } await right(p, m); await pick(p, /^Remove from/); await confirm(p, /^Remove/);
};
S['group/left'] = async w => { const p = w.mira; await right(p, p.locator('[data-flx^="channel.direct-message.dm-list-item."]:visible').filter({hasText: 'Trip'}).first()); await pick(p, /^Leave/); await confirm(p, /^Leave/); };

// ---- status ----
const status = async (p, n) => {
	await clean(p); await flx(p, 'app.user-area.user-area-inner.focus-ring-wrapper').click(); await wait(p, 800);
	await p.locator('[data-flx*="user-area-popout.action-button"]:visible').first().click(); await wait(p, 600);
	await p.getByRole('menuitem', {name: n}).or(p.getByRole('button', {name: n})).or(p.getByText(n, {exact: true})).last().click(); await wait(p, 1200); await clean(p);
};
S['status/idle'] = async w => { await tab(w.noor, 'Online'); await status(w.mira, 'Idle'); };
S['status/do-not-disturb'] = w => status(w.mira, 'Do not disturb');
S['status/do-not-disturb-message'] = async w => { await openDm(w.jonas, 'mira'); await tab(w.mira, 'Online'); await looks(w.mira, false); await say(w.jonas, 'Hush'); await looks(w.mira, true); };
S['status/invisible'] = async w => { await tab(w.noor, 'Online'); await status(w.mira, 'Invisible'); };
S['status/online'] = w => status(w.mira, 'Online');

// ---- private calls ----
const answer = (p, n) => p.locator('[data-flx="voice.incoming-call-ui.call-action.action.click.button"]:visible').nth(n);
const ring = async (p, n) => { await openDm(p, n); await header(p, /^Start voice call/).click(); await wait(p, 600); await box(p).getByRole('button', {name: 'Start voice call'}).click(); await wait(p, 900); await skipSetup(p); await wait(p, 1600); };
// The first call on a PC asks for microphone and headphones first.
const skipSetup = async p => { const b = box(p).getByRole('button', {name: 'Skip', exact: true}); if (await b.count()) { await b.click(); await wait(p, 900); } };
const hangUp = async p => { await clean(p); await p.getByRole('button', {name: 'Disconnect'}).first().click({timeout: 3000}); await wait(p, 1500); };
S['call/rung'] = async w => { await tab(w.mira, 'Online'); await ring(w.noor, 'mira'); };
S['call/refused'] = async w => { await answer(w.mira, 0).click(); await wait(w.mira, 1500); };
S['call/after-refused'] = async w => { await hangUp(w.noor).catch(() => {}); await openDm(w.mira, 'noor'); };
S['call/not-looking'] = async w => { await tab(w.mira, 'Online'); await looks(w.mira, false); await ring(w.noor, 'mira'); };
S['call/withdrawn'] = async w => { await hangUp(w.noor); await looks(w.mira, true); };
S['call/missed-shown'] = w => openDm(w.mira, 'noor');
S['call/taken'] = async w => { await tab(w.mira, 'Online'); await ring(w.noor, 'mira'); await answer(w.mira, 1).click(); await wait(w.mira, 900); await skipSetup(w.mira); await wait(w.mira, 3500); };
S['call/third-rings'] = async w => { await ring(w.jonas, 'mira').catch(() => {}); };
S['call/ended'] = async w => { await hangUp(w.jonas).catch(() => {}); await hangUp(w.noor).catch(() => {}); await hangUp(w.mira).catch(() => {}); };

// ---- away while much happens ----
S['away/gone'] = async w => { await tab(w.mira, 'Online'); await tab(w.noor, 'All'); await w.ask('off?pc=mira'); await wait(w.noor, 2500); };
S['away/much-happens'] = async w => {
	await openDm(w.noor, 'mira'); for (const t of ['While you were away', 'Second', 'Third']) await say(w.noor, t); await menuOn(w.noor, 'Second', /^Edit message/); await w.noor.keyboard.type(' thought'); await w.noor.keyboard.press('Enter'); await wait(w.noor);
	await menuOn(w.noor, 'Third', /^Delete message/); await confirm(w.noor, /^Delete/); await tab(w.jonas, 'All'); await right(w.jonas, row(w.jonas, 'mira')); await pick(w.jonas, 'Remove friend'); await confirm(w.jonas, /^Remove/);
};
S['away/back'] = async w => { await w.ask('on?pc=mira'); await wait(w.mira, 1500); await w.mira.reload(); await wait(w.mira, 8000); };
S['away/back-opened'] = async w => { await openDm(w.mira, 'noor'); await tab(w.jonas, 'All'); };
S['away/service-gone'] = async w => { await w.ask('off?pc=friends'); await wait(w.noor, 6000); };
S['away/service-back'] = async w => { await w.ask('on?pc=friends'); await wait(w.noor, 12000); };
S['away/written-after'] = async w => { await openDm(w.mira, 'noor'); await openDm(w.noor, 'mira'); await say(w.noor, 'All is well'); await sees(w.mira, 'All is well', 15000); };

// ---- the same person on two PCs: scripts/between.sh <name> noor=.. noor2=.. mira=.. -- --only two/ ----
S['two/friends'] = async w => { await tab(w.noor2, 'All'); await tab(w.mira, 'All'); await tab(w.noor, 'Online'); };
S['two/written-on-one'] = async w => { await say2(w, w.noor, 'mira', 'From my first PC'); await openDm(w.noor2, 'mira'); };
const say2 = async (w, p, to, t) => { await openDm(p, to); await say(p, t); };
S['two/answered'] = async w => { await tab(w.noor, 'Online'); await tab(w.noor2, 'Online'); await say2(w, w.mira, 'noor', 'I got it'); };
S['two/read-on-one'] = async w => { await openDm(w.noor2, 'mira'); await wait(w.noor2, 1500); };
S['two/draft-stays-here'] = async w => { await type(w.noor2, 'Not sent yet', 900); await openDm(w.noor, 'mira'); };
S['two/edited-on-other'] = async w => { await menuOn(w.noor2, 'From my first PC', /^Edit message/); await w.noor2.keyboard.press('Control+A'); await w.noor2.keyboard.type('From my second PC'); await w.noor2.keyboard.press('Enter'); await wait(w.noor2, 1500); };
S['two/status'] = async w => { await tab(w.mira, 'Online'); await status(w.noor, 'Idle'); };
S['two/setting'] = async w => { await h.settings(w.noor, 'themes'); await w.noor.getByRole('radio', {name: 'Light theme'}).click(); await wait(w.noor, 1200); await clean(w.noor); await status(w.noor, 'Online'); };
S['two/rung'] = async w => { await tab(w.noor, 'Online'); await tab(w.noor2, 'Online'); await ring(w.mira, 'noor'); };
S['two/taken-on-one'] = async w => { await answer(w.noor2, 1).click(); await wait(w.noor2, 900); await skipSetup(w.noor2); await wait(w.noor2, 3000); };
S['two/ended'] = async w => { await hangUp(w.mira).catch(() => {}); await hangUp(w.noor2).catch(() => {}); };
S['two/unfriended'] = async w => { await tab(w.noor2, 'All'); await right(w.noor, dmItem(w.noor, 'mira')); await pick(w.noor, 'Remove friend'); await confirm(w.noor, /^Remove/); };

// ---- invitations to a community, sent to friends: "Chess" is open, "Vault" is end-to-end encrypted ----
const inside = (p, name) => p.locator(`[aria-label*="${name}"]:visible`).first();
const enter = async (p, name) => { await clean(p); await inside(p, name).click(); await wait(p, 1500); const b = p.getByRole('button', {name: 'Accept and continue'}); if (await b.count()) { await b.first().click(); await wait(p, 900); } };
const joinWith = async (p, name) => {
	const b = box(p), press = async n => { await b.getByRole('button', {name: n}).last().click(); await wait(p, 900); };
	await b.getByText('Join ' + name).first().waitFor({timeout: 20000}); await wait(p, 900); await press('Use a server account');
	await b.locator('input:not([type=password]):not([type=checkbox])').first().fill(p.who_ || 'guest'); for (const i of await b.locator('input[type=password]').all()) await i.fill('Proof-Password-2026!');
	await press(/^(Create account and join|Join)/); await inside(p, name).waitFor({timeout: 25000}); await wait(p, 2500);
};
const joinClub = async (w, name, open) => {
	const p = w.noor, link = await w.ask(`club?name=${name}${open ? '&open=1' : ''}`); await home(p); await flx(p, 'app.sidebar-nav.add-guild-button.button.add-guild').click(); await wait(p, 700);
	await p.getByRole('button', {name: /Join community/}).click(); await wait(p, 1000); await box(p).locator('textarea,input').first().fill(link); await box(p).getByRole('button', {name: 'Join server'}).click();
	await joinWith(p, name); await w.ask(`club-admin?name=${name}`); await wait(p, 1500);
};
const inviteWindow = async (p, name) => { await enter(p, name); await flx(p, 'app.guild-header-shell.button.context-menu-wrapper').click(); await wait(p, 300); await pick(p, 'Invite members'); await wait(p, 1500); };
const inviteTo = (p, n) => box(p).locator('[data-flx="app.recipient-list.friend-item"]').filter({hasText: n}).getByRole('button').first();
const search = (p, t) => flx(p, 'invite.invite-modal.input.set-search-query').fill(t);
const invited = (p, name) => p.getByRole('link', {name: `Join ${name} on Relay`}).locator('visible=true').last();
S['invite/joined'] = w => joinClub(w, 'Chess', true);
S['invite/window'] = w => inviteWindow(w.noor, 'Chess');
S['invite/nobody-found'] = async w => { await search(w.noor, 'zz'); await wait(w.noor); };
S['invite/found'] = async w => { await search(w.noor, 'MI'); await wait(w.noor); };
S['invite/sent'] = async w => { await tab(w.mira, 'Online'); await inviteTo(w.noor, 'mira').click(); await wait(w.noor, 2500); await search(w.noor, ''); await wait(w.noor); };
S['invite/settings'] = async w => { await box(w.noor).getByRole('button', {name: 'Edit invite link'}).click(); await wait(w.noor, 900); };
S['invite/settings-back'] = async w => { await box(w.noor).getByRole('button', {name: 'Create new link'}).click(); await wait(w.noor, 1800); };
S['invite/copied'] = async w => { await box(w.noor).getByRole('button', {name: /^Copy/}).click(); await wait(w.noor, 400); };
S['invite/received'] = async w => { await clean(w.noor); await openDm(w.noor, 'mira'); await openDm(w.mira, 'noor'); await invited(w.mira, 'Chess').waitFor({timeout: 8000}); };
S['invite/clicked'] = async w => { await invited(w.mira, 'Chess').click(); await box(w.mira).getByText('Join with an invitation').first().waitFor({timeout: 20000}); await wait(w.mira, 900); };
S['invite/accepted'] = async w => { await box(w.mira).getByRole('button', {name: 'Join server'}).click(); await joinWith(w.mira, 'Chess'); };
S['invite/used-one'] = async w => { await home(w.mira); await openDm(w.mira, 'noor'); await invited(w.mira, 'Chess').click(); await wait(w.mira, 1500); await box(w.mira).getByRole('button', {name: 'Join server'}).click(); await wait(w.mira, 4000); };
S['invite/only-those-outside'] = async w => { await clean(w.mira); await inviteWindow(w.noor, 'Chess'); };
S['invite/menu-of-friend'] = async w => { await clean(w.noor); await tab(w.noor, 'All'); await right(w.noor, row(w.noor, 'jonas')); await sub(w.noor, /^Invite to community/); await wait(w.noor, 500); };
S['invite/menu-sent'] = async w => { await w.noor.getByRole('menuitem', {name: 'Chess'}).last().click(); await wait(w.noor, 2500); };
S['invite/menu-again-at-once'] = async w => { await openDm(w.noor, 'jonas'); for (const _ of [1, 2]) { await right(w.noor, dmItem(w.noor, 'jonas')); await sub(w.noor, /^Invite to community/); await wait(w.noor, 300); await w.noor.getByRole('menuitem', {name: 'Chess'}).last().click(); await wait(w.noor, 200); } await wait(w.noor, 2500); };
S['invite/server-gone'] = async w => { await clean(w.noor); await inviteWindow(w.noor, 'Chess'); await w.ask('off?pc=Chess'); await wait(w.noor, 1500); await inviteTo(w.noor, 'jonas').click(); await wait(w.noor, 5000); };
S['invite/encrypted-joined'] = async w => { await clean(w.noor); await joinClub(w, 'Vault', false); };
S['invite/encrypted-window'] = w => inviteWindow(w.noor, 'Vault');
S['invite/encrypted-sent'] = async w => { await inviteTo(w.noor, 'mira').click(); await wait(w.noor, 3000); };
S['invite/encrypted-clicked'] = async w => { await clean(w.noor); await openDm(w.mira, 'noor'); await invited(w.mira, 'Vault').click(); await box(w.mira).getByText('Join with an invitation').first().waitFor({timeout: 20000}); await wait(w.mira, 900); };
S['invite/encrypted-accepted'] = async w => { await box(w.mira).getByRole('button', {name: 'Join server'}).click(); await joinWith(w.mira, 'Vault'); };
