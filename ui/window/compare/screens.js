// Every reachable screen of the window: name -> async (p, x) => {...}
//   p  Playwright page of Alex (administrator, signed in), 1440x900
//   x  {m: page of Mira} for what needs a second person; screens that use it are skipped without it
// Each function starts from any state (it goes home first) and stops on the screen to be compared.
// Selectors: data-flx, roles, element ids and English texts only. run.js drives this list.
const flx = (p, n) => p.locator(`[data-flx="${n}"]:visible`);
const wait = (p, ms = 500) => p.waitForTimeout(ms);
const key = async (p, k, ms = 400) => { await p.keyboard.press(k); await wait(p, ms); };
const text = (p, t) => p.getByText(t, {exact: true});

// Quick CSS lives in a frame of its own (same page).
const css = p => p.frameLocator('[data-flx="theme-settings.quick-css-editor-panel.frame"]');
// Close what is open, then stand on the friends page.
const clean = async p => {
	for (let i = 0; i < 8; i++) {
		const n = await p.locator('[role=dialog]:visible,[role=alertdialog]:visible,[role=menu]:visible,[data-flx*="media-viewer"]:visible,[data-flx*="user-area-popout"]:visible').count();
		if (!n && i > 0) break;
		await p.keyboard.press('Escape'); await wait(p, 250);
		const discard = p.getByRole('button', {name: /^(Discard|Reset|Leave without saving|Continue without saving)/});
		if (i > 2 && await discard.count()) { await discard.last().click().catch(() => {}); await wait(p, 300); }
		if (i > 4) { const c = p.locator('[role=dialog]:visible,[role=alertdialog]:visible').last().getByRole('button', {name: /^(Cancel|Close|Not now|Keep|Dismiss)/}); if (await c.count()) await c.last().click({timeout: 800}).catch(() => {}); }
	}
	if (await flx(p, 'theme-settings.quick-css-editor-panel.frame').count()) await css(p).getByRole('button', {name: /^Close/}).first().click({timeout: 3000}).catch(() => {});
	await p.mouse.move(720, 899);
};
const home = async p => { await clean(p); await flx(p, 'app.sidebar-nav.fluxer-button.fluxer-button.select').click(); await wait(p, 300); await flx(p, 'channel.direct-message.dm-list.clickable-item.clickable-item.button').first().click(); await wait(p, 400); };
const friendsTab = async (p, t) => { await home(p); await p.getByRole('tab', {name: t}).click(); await wait(p); };
const guild = async p => { await clean(p); const side = flx(p, 'threads.thread-side-panel.panel-header.channel-header-icon.close'); if (await side.count()) { await side.first().click(); await wait(p, 300); } await flx(p, 'app.sidebar-nav.guild-list-item-presentation.guild-list-item.click').first().click(); await wait(p, 700); };
const item = (p, n) => p.locator(`[data-flx="app.generic-channel-item.focus-target"][aria-label^="${n}"]`).first().locator('xpath=..');
const channel = async (p, n) => { await guild(p); await item(p, n).click(); await wait(p, 900); };
const right = async (p, loc) => { await loc.click({button: 'right'}); await p.locator('[role=menu]:visible').first().waitFor(); await wait(p, 300); };
const pick = async (p, name, ms = 700) => { await p.getByRole('menuitem', {name}).or(p.getByRole('menuitemcheckbox', {name})).first().click(); await wait(p, ms); };
const sub = async (p, name) => { await p.getByRole('menuitem', {name}).first().hover(); await wait(p, 600); };
const message = (p, t) => p.locator('[data-message-id]:visible').filter({hasText: t}).last();
const hoverMessage = async (p, t) => { const m = message(p, t); await m.scrollIntoViewIfNeeded(); await m.hover(); await wait(p, 300); return m; };
const messageMenu = async (p, t) => { await channel(p, 'general'); const m = message(p, t); await m.scrollIntoViewIfNeeded(); await right(p, m); };
const header = (p, n) => p.locator(`[data-flx="${n}"]:visible`).first();
const editor = p => flx(p, 'lexical.composer.lexical-composer-input.composer-inner.editable').first();
const clearEditor = async p => { await editor(p).click(); await p.keyboard.press('Control+A'); await p.keyboard.press('Delete'); await wait(p, 200); };
const type = async (p, t, ms = 700) => { await clearEditor(p); await p.keyboard.type(t, {delay: 15}); await wait(p, ms); };
const settings = async (p, id) => { await clean(p); await flx(p, 'app.user-area.user-area-inner.control-button.settings-click').click(); await p.locator('[id^=settings-tab-]').first().waitFor(); if (id) await p.locator('#settings-tab-' + id).click(); await wait(p, 900); };
const guildSettings = async (p, id) => { await guild(p); await flx(p, 'app.guild-header-shell.button.context-menu-wrapper').click(); await wait(p, 300); await pick(p, /Community settings/); await p.locator('#guild-settings-tab-' + id).click(); await wait(p, 900); };
const channelSettings = async (p, n, id) => { await guild(p); await right(p, item(p, n)); await pick(p, /^(Edit channel|Channel settings|Edit)/); if (id) { await p.locator('#channel-settings-tab-' + id).click(); await wait(p, 700); } };
const dm = async (p, n) => { await home(p); await p.getByRole('button', {name: n}).and(p.locator('a,[role=button],div')).first().click().catch(() => {}); await wait(p, 600); };
const dmItem = (p, n) => p.locator('[data-flx^="channel.direct-message.dm-list-item."]:visible').filter({hasText: n}).first();
const openDm = async (p, n) => { await home(p); await dmItem(p, n).click(); await wait(p, 900); };
const scrollIn = async (p, y) => { const d = p.locator('[role=dialog]:visible').last(); const b = await d.boundingBox(); await p.mouse.move(b.x + b.width * 0.65, b.y + b.height * 0.6); await p.mouse.wheel(0, y); await wait(p, 500); };

const S = {};
exports.screens = S;
exports.helpers = {flx, wait, key, clean, home, guild, channel, item, right, pick, sub, message, editor, type, settings, guildSettings, channelSettings, openDm, dmItem, scrollIn};

// ---- first look at a community that is not end-to-end encrypted ----
S['start/encryption-notice'] = async p => { await channel(p, 'general'); };
S['start/encryption-details'] = async p => { await channel(p, 'general'); const b = p.getByRole('button', {name: 'Details'}); if (await b.count()) await b.first().click(); await wait(p, 900); };
S['start/encryption-accepted'] = async (p, x) => { for (const q of [p, x.m].filter(Boolean)) { await channel(q, 'general'); const b = q.getByRole('button', {name: 'Accept and continue'}); if (await b.count()) await b.first().click(); await wait(q, 700); } };

// ---- friends ----
S['friends/online'] = p => friendsTab(p, 'Online');
S['friends/all'] = p => friendsTab(p, 'All');
S['friends/pending'] = p => friendsTab(p, /^Pending/);
S['friends/add-friend'] = p => friendsTab(p, 'Add friend');
S['friends/search'] = async p => { await friendsTab(p, 'All'); await flx(p, 'channel.direct-message.dm-friends-view.input.set-search-query').fill('mi'); await wait(p); };
S['friends/row-menu'] = async p => { await friendsTab(p, 'All'); await p.getByRole('button', {name: 'More'}).first().click(); await wait(p); };
S['friends/row-context-menu'] = async p => { await friendsTab(p, 'All'); await right(p, flx(p, 'channel.friends.friend-list-item.friend-list-item.open-profile').first()); };
S['friends/create-dm'] = async p => { await home(p); await flx(p, 'channel.direct-message.dm-list.dm-create-button.open-create-dm-modal').click(); await wait(p, 700); };
S['friends/dm-list-menu'] = async p => { await home(p); await right(p, dmItem(p, 'Mira')); };
S['friends/profile-from-row'] = async p => { await friendsTab(p, 'All'); await flx(p, 'channel.friends.friend-list-item.friend-list-item.open-profile').first().click(); await wait(p, 900); };
S['friends/row-hover'] = async p => { await friendsTab(p, 'All'); await flx(p, 'channel.friends.friend-list-item.friend-list-item.open-profile').first().hover(); await wait(p); };

// ---- direct messages ----
S['dm/conversation'] = p => openDm(p, 'Mira');
S['dm/header-more'] = async p => { await openDm(p, 'Mira'); await right(p, dmItem(p, 'Mira')); };
S['dm/profile-panel'] = async p => { await openDm(p, 'Mira'); const b = p.getByRole('button', {name: /(Show|Hide) (user )?profile/i}); if (await b.count()) await b.first().click(); await wait(p); };
S['dm/header-call'] = async p => { await openDm(p, 'Mira'); await p.locator('[data-flx^="channel.channel-header"]').getByRole('button', {name: /voice call/i}).first().hover(); await wait(p, 900); };
S['dm/search'] = async p => { await openDm(p, 'Mira'); await flx(p, 'channel.message-search-bar.message-search-bar.input.text').first().click(); await wait(p, 600); await p.keyboard.type('free'); await p.keyboard.press('Enter'); await wait(p, 1500); };
S['dm/create-group'] = async p => { await openDm(p, 'Mira'); await p.getByRole('button', {name: 'Create group DM'}).first().click(); await wait(p, 800); };
S['dm/profile-from-header'] = async p => { await openDm(p, 'Mira'); await p.getByRole('button', {name: 'Open profile for Mira'}).first().click(); await wait(p, 1000); };
S['dm/add-note'] = async p => { await home(p); await right(p, dmItem(p, 'Mira')); await pick(p, 'Add note'); };
S['dm/friend-nickname'] = async p => { await home(p); await right(p, dmItem(p, 'Mira')); await pick(p, 'Change friend nickname'); };
S['dm/remove-friend'] = async p => { await home(p); await right(p, dmItem(p, 'Mira')); await pick(p, 'Remove friend'); };
S['dm/block'] = async p => { await home(p); await right(p, dmItem(p, 'Mira')); await pick(p, 'Block'); };
S['dm/mute-submenu'] = async p => { await home(p); await right(p, dmItem(p, 'Mira')); await sub(p, /^Mute/); };
S['dm/pinned-in-list'] = async p => { await home(p); await right(p, dmItem(p, 'Mira')); await pick(p, /^(Pin|Unpin) DM/); };
S['dm/pinned-undone'] = async p => { await S['dm/pinned-in-list'](p); };
S['dm/pins'] = async p => { await openDm(p, 'Mira'); await p.getByRole('button', {name: 'Pinned messages'}).first().click(); await wait(p, 700); };

// ---- community and channel list ----
S['community/general'] = p => channel(p, 'general');
S['community/rail-tooltip'] = async p => { await home(p); await flx(p, 'app.sidebar-nav.guild-list-item-presentation.guild-list-item.click').first().hover(); await wait(p, 900); };
S['community/rail-menu'] = async p => { await home(p); await right(p, flx(p, 'app.sidebar-nav.guild-list-item-presentation.guild-list-item.click').first()); };
S['community/header-menu'] = async p => { await guild(p); await flx(p, 'app.guild-header-shell.button.context-menu-wrapper').click(); await wait(p); };
S['community/add'] = async p => { await home(p); await flx(p, 'app.sidebar-nav.add-guild-button.button.add-guild').click(); await wait(p, 700); };
S['community/favourites'] = async p => { await clean(p); await flx(p, 'app.sidebar-nav.favorites-button.fluxer-button.select').click(); await wait(p, 800); };
S['community/channel-menu'] = async p => { await guild(p); await right(p, item(p, 'general')); };
S['community/voice-channel-menu'] = async p => { await guild(p); await right(p, item(p, 'Lounge')); };
S['community/category-menu'] = async p => { await guild(p); await right(p, item(p, 'Projects')); };
S['community/category-collapsed'] = async p => { await guild(p); await item(p, 'Projects').click(); await wait(p); };
S['community/category-expanded'] = async p => { await guild(p); await item(p, 'Projects').click(); await wait(p); };
S['community/list-menu'] = async p => { await guild(p); const b = await item(p, 'Workbench').boundingBox(); await p.mouse.click(b.x + 60, b.y + 150, {button: 'right'}); await wait(p); };
S['community/invite'] = async p => { await guild(p); await flx(p, 'app.guild-header-shell.button.context-menu-wrapper').click(); await wait(p, 300); await pick(p, 'Invite members'); };
S['community/create-channel'] = async p => { await guild(p); await flx(p, 'app.guild-header-shell.button.context-menu-wrapper').click(); await wait(p, 300); await pick(p, 'Create channel'); };
S['community/create-category'] = async p => { await guild(p); await flx(p, 'app.guild-header-shell.button.context-menu-wrapper').click(); await wait(p, 300); await pick(p, 'Create category'); };
S['community/notification-settings'] = async p => { await guild(p); await flx(p, 'app.guild-header-shell.button.context-menu-wrapper').click(); await wait(p, 300); await pick(p, 'Notification settings'); };
S['community/leave'] = async p => { await guild(p); await flx(p, 'app.guild-header-shell.button.context-menu-wrapper').click(); await wait(p, 300); await pick(p, 'Remove from this PC'); };
S['community/channel-notification-menu'] = async p => { await channel(p, 'planning'); await header(p, 'channel.channel-header-components.channel-notification-settings-button.channel-header-icon.click').click(); await wait(p, 600); };
S['community/mute-submenu'] = async p => { await guild(p); await right(p, item(p, 'clips')); await sub(p, /^Mute/); };
S['community/channel-invitation'] = async p => { await guild(p); await right(p, item(p, 'clips')); await pick(p, /Copy invitation/, 900); };
S['community/duplicate-channel'] = async p => { await guild(p); await right(p, item(p, 'clips')); await pick(p, 'Duplicate channel'); };
S['community/channel-notification-modal'] = async p => { await guild(p); await right(p, item(p, 'clips')); await pick(p, 'Notification settings'); };
S['community/delete-category'] = async p => { await guild(p); await right(p, item(p, 'Projects')); await pick(p, 'Delete category'); };
S['community/category-settings'] = async p => { await guild(p); await right(p, item(p, 'Projects')); await pick(p, 'Edit category'); };
S['community/rail-settings-submenu'] = async p => { await home(p); await right(p, flx(p, 'app.sidebar-nav.guild-list-item-presentation.guild-list-item.click').first()); await sub(p, /^Community settings/); };
S['community/invite-edit-link'] = async p => { await S['community/invite'](p); await p.getByRole('button', {name: 'Edit invite link'}).click(); await wait(p, 700); };
S['community/create-server'] = async p => { await S['community/add'](p); await p.getByRole('button', {name: /Create community/}).click(); await wait(p, 1000); };
S['community/join-server'] = async p => { await S['community/add'](p); await p.getByRole('button', {name: /Join community/}).click(); await wait(p, 1000); };
S['community/join-server-wrong-link'] = async p => { await S['community/join-server'](p); await p.locator('[role=dialog]:visible').last().locator('input').first().fill('https://127.0.0.1:1/nothing'); await p.getByRole('button', {name: 'Join server'}).click(); await wait(p, 2500); };
S['community/member-actions'] = async p => { await S['community/members-page'](p); await p.getByRole('button', {name: 'Member actions for Jonas'}).click(); await wait(p, 600); };
S['community/members-role-filter'] = async p => { await S['community/members-page'](p); await p.getByRole('button', {name: 'Filter by roles'}).click(); await wait(p, 600); };
S['community/members-search'] = async p => { await S['community/members-page'](p); await p.getByPlaceholder('Search by name').or(p.getByRole('textbox', {name: 'Search by name'})).first().fill('mir'); await wait(p, 900); };
S['community/favourite-added'] = async p => { await guild(p); await right(p, item(p, 'planning')); await pick(p, /Add to favourites/); await p.keyboard.press('Escape'); await clean(p); await flx(p, 'app.sidebar-nav.favorites-button.fluxer-button.select').click(); await wait(p, 800); };
S['community/favourites-header-menu'] = async p => { await S['community/favourites'](p); await flx(p, 'app.guild-header-shell.button.context-menu-wrapper').first().click(); await wait(p, 600); };
S['community/delete-channel'] = async p => { await guild(p); await right(p, item(p, 'clips')); await pick(p, /^Delete/); };
S['community/members-page'] = async p => { await guild(p); await item(p, 'Members').click(); await wait(p, 1000); };

// ---- channel kinds ----
S['channel/announcement'] = p => channel(p, 'news');
S['channel/empty'] = p => channel(p, 'clips');
S['channel/long-history'] = p => channel(p, 'workshop');
S['channel/long-history-scrolled'] = async p => { await channel(p, 'workshop'); await p.mouse.move(700, 450); await p.mouse.wheel(0, -2500); await wait(p, 900); };
S['channel/private'] = p => channel(p, 'staff-only');
S['channel/topic'] = async p => { await channel(p, 'general'); await header(p, 'channel.channel-header.topic-button.push').click(); await wait(p, 600); };
S['channel/members-hidden'] = async p => { await channel(p, 'planning'); await header(p, 'channel.channel-header.channel-header-icon.toggle-members').click(); await wait(p); };
S['channel/members-shown'] = async p => { await channel(p, 'planning'); await header(p, 'channel.channel-header.channel-header-icon.toggle-members').click(); await wait(p); };
S['channel/header-tooltip'] = async p => { await channel(p, 'general'); await header(p, 'channel.channel-header-components.channel-pins-button.channel-header-icon').hover(); await wait(p, 900); };
S['channel/pins'] = async p => { await channel(p, 'general'); await header(p, 'channel.channel-header-components.channel-pins-button.channel-header-icon').click(); await wait(p, 800); };
S['channel/inbox-mentions'] = async p => { await channel(p, 'general'); await header(p, 'channel.channel-header.inbox-button').click(); await wait(p, 900); };
S['channel/inbox-unread'] = async p => { await S['channel/inbox-mentions'](p); await p.locator('[data-flx$="set-active-tab.button"]').and(p.getByRole('tab', {name: /Unread/i}).or(p.getByRole('button', {name: /Unread/i}))).click(); await wait(p, 900); };
S['channel/inbox-bookmarks'] = async p => { await S['channel/inbox-mentions'](p); await p.locator('[data-flx$="set-active-tab.button"]').and(p.getByRole('tab', {name: /Bookmarks/i}).or(p.getByRole('button', {name: /Bookmarks/i}))).click(); await wait(p, 900); };
S['channel/inbox-mentions-tab'] = async p => { await S['channel/inbox-mentions'](p); await p.locator('[data-flx$="set-active-tab.button"]').and(p.getByRole('tab', {name: /Mentions/i}).or(p.getByRole('button', {name: /Mentions/i}))).click(); await wait(p, 900); };

// ---- threads and forum ----
S['threads/popout'] = async p => { await channel(p, 'general'); await header(p, 'threads.threads-button.channel-header-icon').click(); await wait(p, 800); };
S['threads/open'] = async p => { await S['threads/popout'](p); await text(p, 'Snack planning').last().click(); await wait(p, 900); };
S['threads/closed-tab'] = async p => { await S['threads/popout'](p); await p.getByRole('tab', {name: 'Closed'}).click(); await wait(p); };
S['threads/new-from-popout'] = async p => { await S['threads/popout'](p); await p.locator('[data-flx$="button.create"]:visible').filter({hasText: 'Create thread'}).click(); await wait(p, 800); };
S['threads/new-from-message'] = async p => { await messageMenu(p, 'Three pictures'); await pick(p, /Create thread/i); };
S['forum/list'] = p => channel(p, 'ideas');
S['forum/post'] = async p => { await channel(p, 'ideas'); await text(p, 'Name for the robot').first().click(); await wait(p, 900); };
S['forum/new-post'] = async p => { await channel(p, 'ideas'); await p.getByRole('button', {name: /New post|Create post/i}).first().click(); await wait(p, 700); };
S['forum/post-menu'] = async p => { await channel(p, 'ideas'); await right(p, text(p, 'Name for the robot').first()); };
S['forum/sort'] = async p => { await channel(p, 'ideas'); await p.getByRole('button', {name: 'Sort & view'}).first().click(); await wait(p); };

// ---- messages ----
S['messages/markdown'] = async p => { await channel(p, 'general'); await message(p, 'a quote').scrollIntoViewIfNeeded(); await wait(p); };
S['messages/spoiler-open'] = async p => { await S['messages/markdown'](p); const s = flx(p, 'messaging.markdown.renderers.common.formatting-elements.spoiler-renderer.button.click'); if (await s.count()) await s.first().click(); await wait(p); };
S['messages/hover-actions'] = async p => { await channel(p, 'general'); await hoverMessage(p, 'I do.'); };
S['messages/hover-actions-shift'] = async p => { await channel(p, 'general'); await hoverMessage(p, 'I do.'); await p.keyboard.down('Shift'); await wait(p); };
S['messages/action-more'] = async p => { await p.keyboard.up('Shift'); await channel(p, 'general'); const m = await hoverMessage(p, 'I do.'); await p.locator('[data-flx^="channel.message-action-bar"]').and(p.getByRole('button', {name: 'More', exact: true})).last().click(); await wait(p); };
S['messages/action-react'] = async p => { await channel(p, 'general'); await hoverMessage(p, 'I do.'); await p.locator('[data-flx^="channel.message-action-bar"]').and(p.getByRole('button', {name: 'Add reaction', exact: true})).last().click(); await wait(p, 900); };
S['messages/menu-own'] = p => messageMenu(p, 'I do.');
S['messages/menu-other'] = p => messageMenu(p, 'Three pictures');
S['messages/menu-react-submenu'] = async p => { await messageMenu(p, 'I do.'); await sub(p, /Add reaction/); };
S['messages/edit'] = async p => { await messageMenu(p, 'I do.'); await pick(p, /^Edit/); };
S['messages/reply'] = async p => { await messageMenu(p, 'Three pictures'); await pick(p, /^Reply/); };
S['messages/delete'] = async p => { await messageMenu(p, 'I do.'); await pick(p, /^Delete/); };
S['messages/pin'] = async p => { await messageMenu(p, 'I do.'); await pick(p, /^Pin/); };
S['messages/report'] = async p => { await messageMenu(p, 'Three pictures'); await pick(p, /^Report/); };
S['messages/mark-unread'] = async p => { await messageMenu(p, 'Three pictures'); await pick(p, 'Mark as unread', 900); };
S['messages/bookmark'] = async p => { await messageMenu(p, 'Three pictures'); await pick(p, /bookmark/i); };
S['messages/translate'] = async p => { await messageMenu(p, 'Three pictures'); await pick(p, 'Translate', 1200); };
S['messages/media-submenu'] = async p => { await channel(p, 'general'); await right(p, p.getByRole('button', {name: 'Open image in full view'}).first()); await sub(p, 'More media actions'); };
S['messages/unpin'] = async p => { await messageMenu(p, 'Look at this picture'); await pick(p, /^Unpin/); };
S['messages/view-reactions'] = async p => { await messageMenu(p, 'Look at this picture'); await pick(p, /reactions/i); };
S['messages/reaction-tooltip'] = async p => { await channel(p, 'general'); await flx(p, 'channel.message-reactions.message-reaction-item.reaction-button.click').first().hover(); await wait(p, 900); };
S['messages/poll-results'] = async p => { await channel(p, 'general'); await p.getByRole('button', {name: /Show results|Hide results/}).last().click(); await wait(p); };
S['messages/poll-vote'] = async p => { await channel(p, 'general'); const r = p.getByRole('radio', {name: 'Saturday'}); if (await r.count()) { await r.last().click(); await p.getByRole('button', {name: 'Vote'}).last().click(); } await wait(p, 700); };
S['messages/image-viewer'] = async p => { await channel(p, 'general'); await p.getByRole('button', {name: 'Open image in full view'}).first().click(); await wait(p, 900); };
S['messages/gallery-viewer'] = async p => { await channel(p, 'general'); await p.locator('[data-flx="channel.embeds.attachments.attachment-grid-item.clickable-button"]').nth(1).click(); await wait(p, 900); await key(p, 'ArrowRight', 600); };
S['messages/image-menu'] = async p => { await channel(p, 'general'); await right(p, p.getByRole('button', {name: 'Open image in full view'}).first()); };
S['messages/text-file-expanded'] = async p => { await channel(p, 'general'); await p.getByRole('button', {name: /^(Expand|Collapse)/}).last().click(); await wait(p, 600); };
S['messages/text-file-fullscreen'] = async p => { await channel(p, 'general'); await p.getByRole('button', {name: 'View whole file'}).click(); await wait(p, 800); };
S['messages/text-file-language'] = async p => { await channel(p, 'general'); await p.getByRole('combobox', {name: 'Change language'}).click(); await wait(p, 600); };
S['messages/audio-playing'] = async p => { await channel(p, 'general'); await flx(p, 'voice.media-player.inline-audio-player.play-button.play-toggle').last().click(); await wait(p, 600); };
S['messages/audio-speed'] = async p => { await channel(p, 'general'); await flx(p, 'voice.media-player.media-playback-rate.button.click').last().click(); await wait(p); };
S['messages/emoji-card'] = async p => { await channel(p, 'general'); await flx(p, 'messaging.markdown.renderers.emoji-renderer.button.open-info-card').first().click(); await wait(p, 600); };
S['messages/mention-profile'] = async p => { await channel(p, 'general'); await flx(p, 'messaging.markdown.renderers.mention-renderer.button.stop-propagation').last().click(); await wait(p, 800); };
S['messages/timestamp-tooltip'] = async p => { await channel(p, 'general'); await message(p, 'I do.').locator('time').first().hover(); await wait(p, 1000); };
S['messages/link-menu'] = async p => { await channel(p, 'general'); await right(p, p.getByRole('link', {name: /example.com/}).first()); };

// ---- composer ----
S['composer/typed-markdown'] = async p => { await channel(p, 'planning'); await type(p, '**bold** _italic_ `code` ~~gone~~ ||spoiler|| <@'); };
S['composer/multiline'] = async p => { await channel(p, 'planning'); await clearEditor(p); for (const l of ['one', 'two', 'three', 'four']) { await p.keyboard.type(l); await p.keyboard.press('Shift+Enter'); } await wait(p); };
S['composer/mention-autocomplete'] = async p => { await channel(p, 'planning'); await type(p, '@'); };
S['composer/channel-autocomplete'] = async p => { await channel(p, 'planning'); await type(p, '#'); };
S['composer/emoji-autocomplete'] = async p => { await channel(p, 'planning'); await type(p, ':sm'); };
S['composer/slash-commands'] = async p => { await channel(p, 'planning'); await type(p, '/'); };
S['composer/plus-menu'] = async p => { await channel(p, 'planning'); await clearEditor(p); await p.getByRole('button', {name: 'Open menu'}).click(); await wait(p); };
S['composer/plus-menu-customise'] = async p => { await S['composer/plus-menu'](p); await sub(p, /Customi[sz]e/); };
const poll = async (p, question, ...answers) => {
  await flx(p, 'messaging.poll-form.textarea.change').fill(question);
  for (const [i, answer] of answers.entries()) await flx(p, 'messaging.poll-form.poll-answer-field.input.change').nth(i).fill(answer);
};
// Need a relay-web and a present window of 2.1.2 or newer: not among the saved screens (scripts/compare-live.sh).
S['poll/open'] = async p => { await S['composer/plus-menu'](p); await pick(p, 'Create poll', 900); };
S['poll/missing'] = async p => { await S['poll/open'](p); await poll(p, '', 'Soup', 'soup '); await p.getByRole('button', {name: 'Post'}).click(); await wait(p, 600); };
S['poll/three-answers'] = async p => { await S['poll/open'](p); await p.getByRole('button', {name: 'Add answer'}).click(); await poll(p, 'What do we eat?', 'Soup', 'Pizza', 'Nothing'); await wait(p, 600); };
S['poll/answer-removed'] = async p => { await S['poll/three-answers'](p); await p.getByRole('button', {name: 'Remove answer 2'}).click(); await wait(p, 600); };
S['poll/most-answers'] = async p => { await S['poll/open'](p); const add = p.getByRole('button', {name: 'Add answer'}); while (await add.count()) await add.click(); await wait(p, 600); };
S['poll/posted'] = async p => { await S['poll/three-answers'](p); await p.getByRole('switch').last().click(); await p.getByRole('button', {name: 'Post'}).click(); await wait(p, 1500); };
S['poll/voted'] = async p => { await channel(p, 'planning'); await p.getByRole('checkbox', {name: 'Soup'}).last().click(); await p.getByRole('checkbox', {name: 'Nothing'}).last().click(); await p.getByRole('button', {name: 'Vote'}).last().click(); await wait(p, 900); };
S['composer/slash-unknown-sent'] = async p => { await channel(p, 'planning'); await type(p, '/poll'); await p.keyboard.press('Enter'); await wait(p, 900); };
S['composer/create-thread'] = async p => { await S['composer/plus-menu'](p); await pick(p, 'Create thread', 900); };
S['composer/voice-message'] = async p => { await S['composer/plus-menu'](p); await pick(p, /voice message/i, 900); };
S['composer/selection-menu'] = async p => { await channel(p, 'planning'); await type(p, 'some words here'); await p.keyboard.press('Control+A'); await wait(p, 600); };
S['composer/context-menu'] = async p => { await channel(p, 'planning'); await type(p, 'some words here'); await p.keyboard.press('Control+A'); await editor(p).click({button: 'right'}); await wait(p, 600); };
S['composer/emoji-picker'] = async p => { await channel(p, 'planning'); await clearEditor(p); await p.getByRole('button', {name: 'Emojis'}).click(); await wait(p, 900); };
S['composer/emoji-picker-search'] = async p => { await S['composer/emoji-picker'](p); await p.keyboard.type('cat'); await wait(p, 700); };
S['composer/emoji-picker-skin'] = async p => { await S['composer/emoji-picker'](p); await p.getByRole('button', {name: /skin/i}).first().click(); await wait(p); };
S['composer/emoji-hover'] = async p => { await S['composer/emoji-picker'](p); await flx(p, 'channel.emoji-picker.virtual-row.virtual-row-renderer.emoji-renderer').nth(5).hover(); await wait(p, 500); };
S['composer/sticker-picker'] = async p => { await channel(p, 'planning'); await p.getByRole('button', {name: 'Stickers'}).click(); await wait(p, 900); };
S['composer/gif-picker'] = async p => { await channel(p, 'planning'); await p.getByRole('button', {name: 'GIFs'}).click(); await wait(p, 900); };
S['composer/media-picker'] = async p => { await channel(p, 'planning'); await p.getByRole('button', {name: 'Media', exact: true}).click(); await wait(p, 900); };
const attach = async (p, files) => { await channel(p, 'planning'); await clearEditor(p); const [c] = await Promise.all([p.waitForEvent('filechooser'), (async () => { await p.getByRole('button', {name: 'Open menu'}).click(); await wait(p, 300); await p.getByRole('menuitem', {name: /Upload|file/i}).first().click(); })()]); await c.setFiles(files); await wait(p, 900); };
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAoAAAAKCAYAAACNMs+9AAAAFUlEQVR42mNk+M9Qz0AEYBxVSF+FABJADveWkH6oAAAAAElFTkSuQmCC', 'base64');
S['composer/attachments'] = p => attach(p, [{name: 'red.png', mimeType: 'image/png', buffer: PNG}, {name: 'plan.txt', mimeType: 'text/plain', buffer: Buffer.from('a plan')}]);
S['composer/attachment-edit'] = async p => { await S['composer/attachments'](p); await flx(p, 'channel.channel-attachment-area.sortable-attachment-item.clickable-media.button').first().hover(); await p.getByRole('button', {name: 'Edit attachment'}).first().click(); await wait(p, 700); };
S['composer/attachments-cleared'] = async p => { await channel(p, 'planning'); for (let i = 0; i < 4; i++) { const r = p.locator('[data-flx*="attachment"]').getByRole('button', {name: /Remove/i}); if (!await r.count()) break; await r.first().click({force: true}); await wait(p, 300); } await clearEditor(p); };

// ---- search and quick switcher ----
S['search/quick-switcher'] = async p => { await home(p); await key(p, 'Control+k', 800); };
S['search/quick-switcher-query'] = async p => { await S['search/quick-switcher'](p); await p.keyboard.type('wo'); await wait(p, 600); };
S['search/focused'] = async p => { await channel(p, 'general'); await flx(p, 'channel.message-search-bar.message-search-bar.input.text').click(); await wait(p, 600); };
S['search/filter-from'] = async p => { await S['search/focused'](p); await p.keyboard.type('from:'); await wait(p, 600); };
S['search/results'] = async p => { await S['search/focused'](p); await p.keyboard.type('snacks'); await p.keyboard.press('Enter'); await wait(p, 1500); };
S['search/no-results'] = async p => { await S['search/focused'](p); await p.keyboard.press('Control+A'); await p.keyboard.type('zzzznothing'); await p.keyboard.press('Enter'); await wait(p, 1500); };
S['search/scope-menu'] = async p => { await channel(p, 'general'); await flx(p, 'channel.message-search-bar.message-search-bar.scope-button.scope-menu-open').click(); await wait(p); };
S['search/closed'] = async p => { await channel(p, 'general'); const c = p.getByRole('button', {name: /Clear search|Close search/i}); if (await c.count()) await c.first().click(); await wait(p); };

// ---- people ----
S['people/member-popout'] = async p => { await channel(p, 'general'); await flx(p, 'channel.member-list-item.focus-ring-wrapper').filter({hasText: 'Mira'}).click(); await wait(p, 900); };
S['people/member-menu'] = async p => { await channel(p, 'general'); await right(p, flx(p, 'channel.member-list-item.focus-ring-wrapper').filter({hasText: 'Jonas'})); };
S['people/member-roles-submenu'] = async p => { await S['people/member-menu'](p); await sub(p, /Roles/); };
S['people/full-profile'] = async p => { await channel(p, 'general'); await right(p, flx(p, 'channel.member-list-item.focus-ring-wrapper').filter({hasText: 'Mira'})); await pick(p, /profile/i, 1000); };
S['people/kick'] = async p => { await S['people/member-menu'](p); await pick(p, /^(Kick|Remove from)/); };
S['people/ban'] = async p => { await S['people/member-menu'](p); await pick(p, /^Ban/); };
S['people/timeout'] = async p => { await S['people/member-menu'](p); await pick(p, /^Time.?out/i); };
S['people/block'] = async p => { await S['people/member-menu'](p); await pick(p, /^Block/); };
S['people/note'] = async p => { await S['people/member-menu'](p); await pick(p, /note/i); };
S['people/user-area-popout'] = async p => { await home(p); await flx(p, 'app.user-area.user-area-inner.focus-ring-wrapper').click(); await wait(p, 800); };
S['people/custom-status'] = async p => { await S['people/user-area-popout'](p); await p.locator('[data-flx$="open-custom-status.button"]:visible').click(); await wait(p, 800); };
S['people/status-menu'] = async p => { await S['people/user-area-popout'](p); await p.locator('[data-flx*="user-area-popout.action-button"]:visible').first().click(); await wait(p, 600); };
S['people/mute-menu'] = async p => { await home(p); await flx(p, 'app.user-area.user-area-inner.control-button.mute').click({button: 'right'}); await wait(p, 600); };
S['people/edit-profile-from-popout'] = async p => { await S['people/user-area-popout'](p); await p.getByRole('button', {name: 'Edit profile'}).click(); await wait(p, 900); };
S['people/own-profile'] = async p => { await S['people/user-area-popout'](p); await p.getByRole('button', {name: 'View profile'}).first().click(); await wait(p, 1000); };
S['people/profile-mutual-communities'] = async p => { await S['people/full-profile'](p); await p.getByRole('tab', {name: /Mutual communities/}).or(p.getByRole('button', {name: /Mutual communities/})).first().click(); await wait(p, 600); };
S['people/profile-mutual-friends'] = async p => { await S['people/full-profile'](p); await p.getByRole('tab', {name: /Mutual friends/}).or(p.getByRole('button', {name: /Mutual friends/})).first().click(); await wait(p, 600); };
S['people/profile-more-actions'] = async p => { await S['people/full-profile'](p); await p.getByRole('button', {name: 'More actions'}).last().click(); await wait(p, 600); };
S['people/add-role'] = async p => { await S['people/member-popout'](p); await p.getByRole('button', {name: 'Add role'}).last().click(); await wait(p, 600); };
S['people/report-profile'] = async p => { await S['people/member-menu'](p); await pick(p, 'Report profile'); };
S['people/deafen-menu'] = async p => { await home(p); await flx(p, 'app.user-area.user-area-inner.control-button.deafen').click({button: 'right'}); await wait(p, 600); };
S['people/muted-deafened'] = async p => { await home(p); await flx(p, 'app.user-area.user-area-inner.control-button.deafen').click(); await wait(p, 600); };
S['people/undeafened'] = async p => { await home(p); await flx(p, 'app.user-area.user-area-inner.control-button.deafen').click(); await wait(p, 600); };
S['people/settings-menu'] = async p => { await home(p); await flx(p, 'app.user-area.user-area-inner.control-button.settings-click').click({button: 'right'}); await wait(p, 600); };

// ---- settings of the person ----
S['settings/profile'] = async p => { await settings(p); await flx(p, 'app.desktop-settings-view.user-profile.profile-tab-select').click(); await wait(p, 700); };
S['settings/profile-colour'] = async p => { await S['settings/profile'](p); await flx(p, 'ui.form.color-picker-field.swatch').first().click(); await wait(p, 600); };
const TABS = ['account_security', 'privacy_safety', 'relay_encryption', 'appearance', 'themes', 'notifications', 'chat_settings', 'voice_video', 'relay_connections', 'accessibility', 'language', 'keybinds', 'advanced_settings', 'relay_storage', 'relay_updates', 'relay_help'];
for (const t of TABS) {
	S[`settings/${t}`] = p => settings(p, t);
	S[`settings/${t}-end`] = async p => { await settings(p, t); await scrollIn(p, 60000); };
}
S['settings/search'] = async p => { await settings(p); await flx(p, 'app.settings-search.input.query-change.text').fill('sound'); await wait(p, 700); };
S['settings/sign-out'] = async p => { await settings(p); await flx(p, 'app.settings-modal-layout.settings-modal-sidebar-item.button--2').click(); await wait(p, 700); };

// ---- settings of a community ----
const GTABS = ['overview', 'roles', 'audit_log', 'relay_hosting', 'relay_hosts', 'relay_backups', 'relay_uploads', 'relay_reports', 'emoji', 'stickers', 'webhooks', 'relay_chat_features', 'relay_discord', 'members', 'invites', 'bans'];
for (const t of GTABS) {
	S[`community-settings/${t}`] = p => guildSettings(p, t);
	if (t !== 'members') S[`community-settings/${t}-end`] = async p => { await guildSettings(p, t); await scrollIn(p, 60000); };
}

// ---- settings of a channel ----
S['channel-settings/first'] = p => channelSettings(p, 'planning');
S['channel-settings/permissions'] = p => channelSettings(p, 'planning', 'permissions');

for (const t of ['overview', 'permissions', 'invites', 'webhooks']) S[`channel-settings/text-${t}`] = p => channelSettings(p, 'planning', t);
S['channel-settings/voice'] = p => channelSettings(p, 'Lounge', 'overview');
S['channel-settings/forum'] = p => channelSettings(p, 'ideas', 'overview');
S['channel-settings/forum-tag'] = async p => { await channelSettings(p, 'ideas', 'overview'); await p.getByRole('button', {name: 'Add tag'}).first().click(); await wait(p, 700); };
S['channel-settings/category-permissions'] = async p => { await guild(p); await right(p, item(p, 'Projects')); await pick(p, 'Edit category'); await p.locator('#channel-settings-tab-permissions').click(); await wait(p, 700); };
S['channel-settings/unsaved'] = async p => { await channelSettings(p, 'planning', 'overview'); await p.locator('[role=dialog]:visible input').first().fill('planning-2'); await wait(p, 700); };
S['channel-settings/unsaved-close'] = async p => { await S['channel-settings/unsaved'](p); await p.keyboard.press('Escape'); await wait(p, 700); };

// ---- inside the community settings ----
S['community-settings/role-colour'] = async p => { await guildSettings(p, 'roles'); await text(p, 'Builder').last().click(); await wait(p, 600); await flx(p, 'ui.form.color-picker-field.swatch').first().click(); await wait(p, 600); };
S['community-settings/role-second'] = async p => { await guildSettings(p, 'roles'); await text(p, 'Builder').last().click(); await wait(p, 600); };
S['community-settings/role-unsaved'] = async p => { await guildSettings(p, 'roles'); await text(p, 'Builder').last().click(); await wait(p, 600); await p.locator('[role=dialog]:visible [role=switch]').nth(1).click(); await wait(p, 600); };
S['community-settings/role-menu'] = async p => { await guildSettings(p, 'roles'); await text(p, 'Builder').last().click({button: 'right'}); await wait(p, 600); };
S['community-settings/role-delete'] = async p => { await guildSettings(p, 'roles'); await text(p, 'Builder').last().click(); await wait(p, 600); await p.getByRole('button', {name: 'Delete role'}).click(); await wait(p, 600); };
S['community-settings/emoji-rename'] = async p => { await guildSettings(p, 'emoji'); await p.locator('[data-flx$="idle-button.start-edit"]').first().click(); await wait(p, 600); };
S['community-settings/emoji-delete'] = async p => { await guildSettings(p, 'emoji'); await p.locator('[data-flx*="emoji-list-item"]').and(p.getByRole('button', {name: 'Delete'})).first().click(); await wait(p, 600); };
S['community-settings/emoji-upload'] = async p => { await guildSettings(p, 'emoji'); const [c] = await Promise.all([p.waitForEvent('filechooser'), p.getByRole('button', {name: 'Upload emoji'}).click()]); await c.setFiles({name: 'red.png', mimeType: 'image/png', buffer: PNG}); await wait(p, 1500); };
S['community-settings/sticker-upload'] = async p => { await guildSettings(p, 'stickers'); const [c] = await Promise.all([p.waitForEvent('filechooser'), p.getByRole('button', {name: /Upload sticker/}).click()]); await c.setFiles({name: 'red.png', mimeType: 'image/png', buffer: PNG}); await wait(p, 1500); };
S['community-settings/webhook-open'] = async p => { await guildSettings(p, 'webhooks'); await p.getByRole('button', {name: /Webhook Builder bot/}).click(); await wait(p, 700); };
S['community-settings/webhook-delete'] = async p => { await S['community-settings/webhook-open'](p); await p.getByRole('button', {name: /^Delete/}).first().click(); await wait(p, 700); };
S['community-settings/audit-row'] = async p => { await guildSettings(p, 'audit_log'); await p.locator('[role=dialog]:visible [aria-expanded=false]').last().click(); await wait(p, 600); };
S['community-settings/member-menu'] = async p => { await guildSettings(p, 'members'); await p.getByRole('button', {name: 'Member actions for Mira'}).click(); await wait(p, 600); };
S['community-settings/hosts-move'] = async p => { await guildSettings(p, 'relay_hosts'); await p.getByRole('button', {name: /Move this community/}).click(); await wait(p, 1200); };
S['community-settings/backups-restore'] = async p => { await guildSettings(p, 'relay_backups'); await p.getByRole('button', {name: /Restore a server backup/}).first().click(); await wait(p, 900); };
S['community-settings/unsaved'] = async p => { await guildSettings(p, 'overview'); await p.locator('[role=dialog]:visible input[type=text]').first().fill('The Commons 2'); await wait(p, 700); };

// ---- inside the settings ----
S['settings/account-password'] = async p => { await settings(p, 'account_security'); await p.getByRole('button', {name: /Change password/i}).first().click(); await wait(p, 800); };
S['settings/account-sub-security'] = async p => { await settings(p, 'account_security'); await p.getByRole('treeitem', {name: 'Security'}).click(); await wait(p, 800); };
S['settings/account-sub-blocked'] = async p => { await settings(p, 'account_security'); await p.getByRole('treeitem', {name: 'Blocked users'}).click(); await wait(p, 800); };
S['settings/themes-quick-css'] = async p => { await settings(p, 'themes'); await p.getByRole('treeitem', {name: 'Quick CSS'}).click(); await wait(p, 900); };
S['settings/themes-colours'] = async p => { await settings(p, 'themes'); await p.getByRole('treeitem', {name: 'Colours and fonts'}).click(); await wait(p, 900); };
S['settings/themes-share'] = async p => { await settings(p, 'themes'); await p.getByRole('treeitem', {name: 'Share and back up'}).click(); await wait(p, 900); };
S['settings/voice-video-video'] = async p => { await settings(p, 'voice_video'); await p.getByRole('treeitem', {name: 'Video', exact: true, level: 2}).click(); await wait(p, 900); };
S['settings/voice-video-in-call'] = async p => { await settings(p, 'voice_video'); await p.getByRole('treeitem', {name: 'In-call behaviour'}).click(); await wait(p, 900); };
S['settings/chat-input'] = async p => { await settings(p, 'chat_settings'); await p.getByRole('treeitem', {name: 'Input'}).click(); await wait(p, 900); };
S['settings/notifications-sounds'] = async p => { await settings(p, 'notifications'); await p.getByRole('treeitem', {name: 'Sounds'}).click(); await wait(p, 900); };
S['settings/keybind-record'] = async p => { await settings(p, 'keybinds'); await p.locator('[role=dialog]:visible').getByRole('button', {name: /Add|Record|keybind/i}).first().click(); await wait(p, 700); };
S['settings/avatar-source'] = async p => { await S['settings/profile'](p); await p.getByRole('button', {name: 'Change avatar'}).click(); await wait(p, 700); };
S['settings/select-open'] = async p => { await settings(p, 'language'); await p.locator('[role=dialog]:visible [role=combobox]').first().click(); await wait(p, 600); };
S['settings/theme-light'] = async p => { await settings(p, 'themes'); await p.getByRole('radio', {name: 'Light theme'}).click(); await wait(p, 900); };
S['settings/theme-dark-again'] = async p => { await settings(p, 'themes'); await p.getByRole('radio', {name: 'Dark theme', exact: true}).click(); await wait(p, 900); };
S['settings/shortcuts-cheatsheet'] = async p => { await home(p); await key(p, 'Control+/', 900); };

// ---- more states (second round) ----
const say = async (q, chan, t) => { await channel(q, chan); await type(q, t, 300); await key(q, 'Enter', 700); };
S['channel/older-loaded'] = async p => { await channel(p, 'workshop'); await p.mouse.move(700, 450); for (let i = 0; i < 6; i++) { await p.mouse.wheel(0, -3000); await wait(p, 500); } };
S['channel/typing'] = async (p, x) => { await channel(p, 'planning'); await channel(x.m, 'planning'); await editor(x.m).click(); await x.m.keyboard.type('I am typing', {delay: 60}); await wait(p, 1200); };
S['channel/new-message-from-other'] = async (p, x) => { await x.m.keyboard.press('Enter'); await wait(p, 1500); };
S['channel/unread-elsewhere'] = async (p, x) => { await channel(p, 'news'); await say(x.m, 'planning', 'A new plan @Alex now'); await wait(p, 1200); };
S['channel/unread-opened'] = async p => { await item(p, 'planning').click(); await wait(p, 1200); };
S['dm/unread-on-rail'] = async (p, x) => { await channel(p, 'news'); await openDm(x.m, 'Alex'); await type(x.m, 'Are you coming?', 300); await key(x.m, 'Enter', 1500); };
S['dm/unread-rail-menu'] = async p => { await right(p, p.locator('[data-flx^="app.sidebar-nav.guild-list-dm-item"]:visible').first()); };
S['dm/unread-opened'] = async p => { await clean(p); await p.locator('[data-flx="app.sidebar-nav.guild-list-dm-item.dm-list-item.button.select"]:visible').first().click(); await wait(p, 1200); };
S['community/favourite-menu'] = async p => { await S['community/favourites'](p); await right(p, flx(p, 'app.favorites-channel-list-content.favorite-channel-item.span--2').first()); };
S['community/dragging-channel'] = async p => { await guild(p); const a = await item(p, 'planning').boundingBox(), b = await item(p, 'clips').boundingBox(); await p.mouse.move(a.x + 60, a.y + 12); await p.mouse.down(); await p.mouse.move(a.x + 60, a.y, {steps: 5}); await p.mouse.move(b.x + 60, b.y + 4, {steps: 10}); await wait(p, 500); };
S['community/dropped-channel'] = async p => { await p.mouse.up(); await wait(p, 1200); };
S['community/drag-back'] = async p => { await guild(p); await item(p, 'planning').dragTo(item(p, 'ideas'), {targetPosition: {x: 60, y: 3}}); await wait(p, 1200); };
S['messages/everyone'] = async p => { await channel(p, 'planning'); await type(p, '@everyone hello', 400); await key(p, 'Escape'); await key(p, 'Enter', 900); };
S['messages/send-csv'] = async p => { await attach(p, [{name: 'list.csv', mimeType: 'text/csv', buffer: Buffer.from('name,count\napples,3\npears,5\n')}]); await editor(p).click(); await key(p, 'Enter', 3000); };
S['messages/select-text'] = async p => { await channel(p, 'general'); const a = await message(p, 'I do.').boundingBox(); await p.mouse.move(a.x + 70, a.y + 30); await p.mouse.down(); await p.mouse.move(a.x + 300, a.y + a.height - 6, {steps: 8}); await p.mouse.up(); await key(p, 'Control+c', 500); };
S['messages/image-favourite'] = async p => { await channel(p, 'general'); const m = message(p, 'Look at this picture'); await m.scrollIntoViewIfNeeded(); await m.getByRole('button', {name: 'Open image in full view'}).hover(); await m.getByRole('button', {name: 'Add to favourites'}).click(); await wait(p, 900); };
S['composer/media-picker-filled'] = async p => { await channel(p, 'planning'); await p.getByRole('button', {name: 'Media', exact: true}).click(); await wait(p, 900); };
S['composer/mention-pill'] = async p => { await channel(p, 'planning'); await type(p, 'Hi @Mi', 700); await key(p, 'Tab', 400); await p.keyboard.type(' see #gen', {delay: 20}); await wait(p, 600); await key(p, 'Tab', 400); await p.keyboard.type(' :tad', {delay: 20}); await wait(p, 600); await key(p, 'Tab', 500); };
S['composer/mention-pill-sent'] = async p => { await S['composer/mention-pill'](p); await key(p, 'Enter', 1200); };
S['composer/command-slots'] = async p => { await channel(p, 'planning'); await type(p, '/kick', 700); await key(p, 'Tab', 700); };
S['composer/command-slot-filled'] = async p => { await S['composer/command-slots'](p); await p.keyboard.type('Jo', {delay: 30}); await wait(p, 800); };
S['composer/command-gone'] = async p => { await key(p, 'Escape'); await channel(p, 'planning'); await clearEditor(p); await key(p, 'Backspace'); await clearEditor(p); };
S['composer/paste-picture'] = async p => { await channel(p, 'planning'); await clearEditor(p); await p.evaluate(b => { const d = new DataTransfer(); d.items.add(new File([Uint8Array.from(atob(b), c => c.charCodeAt(0))], 'pasted.png', {type: 'image/png'})); document.activeElement.dispatchEvent(new ClipboardEvent('paste', {clipboardData: d, bubbles: true, cancelable: true})); }, PNG.toString('base64')); await wait(p, 1200); };
S['composer/drop-file'] = async p => { await S['composer/attachments-cleared'](p); await p.evaluate(b => { const d = new DataTransfer(); d.items.add(new File([Uint8Array.from(atob(b), c => c.charCodeAt(0))], 'dropped.png', {type: 'image/png'})); const e = document.querySelector('[data-flx="channel.messages.scroller"]'); for (const k of ['dragenter', 'dragover']) e.dispatchEvent(new DragEvent(k, {dataTransfer: d, bubbles: true, cancelable: true})); }, PNG.toString('base64')); await wait(p, 700); };
S['composer/dropped'] = async p => { await p.evaluate(b => { const d = new DataTransfer(); d.items.add(new File([Uint8Array.from(atob(b), c => c.charCodeAt(0))], 'dropped.png', {type: 'image/png'})); (document.querySelector('[data-flx*="upload-drop"]') || document.querySelector('[data-flx="channel.messages.scroller"]')).dispatchEvent(new DragEvent('drop', {dataTransfer: d, bubbles: true, cancelable: true})); }, PNG.toString('base64')); await wait(p, 1200); };
S['composer/sticker-pending'] = async p => { await S['composer/attachments-cleared'](p); await S['composer/sticker-picker'](p); await flx(p, 'channel.sticker-picker.virtual-row.sticker-button.sticker-button.sticker-click').first().click(); await wait(p, 900); };
for (const f of ['in', 'has', 'mentions', 'before', 'pinned']) S[`search/filter-${f}`] = async p => { await S['search/closed'](p); await S['search/focused'](p); await p.keyboard.press('Control+A'); await p.keyboard.press('Delete'); await p.keyboard.type(f + ':', {delay: 20}); await wait(p, 700); };
S['search/filter-chosen'] = async p => { await S['search/filter-from'](p); await key(p, 'ArrowDown'); await key(p, 'Enter', 500); await p.keyboard.type(' Look', {delay: 20}); await key(p, 'Enter', 1500); };
S['search/cleared'] = async p => { await channel(p, 'general'); await flx(p, 'channel.message-search-bar.message-search-bar.input.text').click(); await key(p, 'Control+a'); await key(p, 'Delete'); await key(p, 'Escape'); await S['search/closed'](p); };
S['people/report-next'] = async p => { await S['people/report-profile'](p); await flx(p, 'moderation.report-flow.report-flow-option-list.row.choose.button').first().click(); await wait(p, 700); };
S['people/report-last'] = async p => { await S['people/report-next'](p); for (let i = 0; i < 3; i++) { const o = flx(p, 'moderation.report-flow.report-flow-option-list.row.choose.button'); if (!await o.count()) break; await o.first().click(); await wait(p, 600); } };
S['settings/appearance-dense'] = async p => { await settings(p, 'appearance'); await p.getByRole('treeitem', {name: 'Messages', exact: true, level: 2}).click(); await wait(p, 600); await p.getByRole('radio', {name: /Dense/}).first().click(); await wait(p, 900); };
S['channel/dense'] = p => channel(p, 'general');
S['channel/dense-long'] = p => channel(p, 'workshop');
S['settings/appearance-comfy'] = async p => { await settings(p, 'appearance'); await p.getByRole('treeitem', {name: 'Messages', exact: true, level: 2}).click(); await wait(p, 600); await p.getByRole('radio', {name: /Comfy/}).first().click(); await wait(p, 900); };
S['settings/quick-css-editor'] = async p => { await settings(p, 'themes'); await p.getByRole('button', {name: 'Open quick CSS editor'}).click(); await wait(p, 2500); };
S['settings/quick-css-typed'] = async p => { await S['settings/quick-css-editor'](p); await css(p).locator('.cm-content').first().click(); await p.keyboard.type('.relay-test { colour: red', {delay: 15}); await wait(p, 1500); };
for (const t of ['Colours and fonts', 'Themes', 'Assets', 'Reference']) S[`settings/quick-css-${t.split(' ')[0].toLowerCase()}`] = async p => { await S['settings/quick-css-editor'](p); await css(p).getByRole('tab', {name: t}).or(css(p).getByRole('button', {name: t, exact: true})).first().click(); await wait(p, 900); };
S['settings/quick-css-emptied'] = async p => { await S['settings/quick-css-editor'](p); await css(p).locator('.cm-content').first().click(); await key(p, 'Control+a'); await key(p, 'Delete', 900); };
S['settings/theme-coal'] = async p => { await settings(p, 'themes'); await p.getByRole('radio', {name: 'Coal theme'}).click(); await wait(p, 900); };
S['settings/theme-after-coal'] = async p => { await settings(p, 'themes'); await p.getByRole('radio', {name: 'Dark theme', exact: true}).click(); await wait(p, 900); };
const language = async (p, n) => { const b = p.locator('[role=dialog]:visible [data-flx="ui.form.combobox.input"]').first(); await b.click(); await wait(p, 300); await b.fill(n); await wait(p, 400); await p.getByRole('option').first().click(); await wait(p, 2500); };
S['settings/language-list'] = async p => { await settings(p, 'language'); await p.locator('[role=dialog]:visible [data-flx="ui.form.combobox.input"]').first().click(); await wait(p, 700); };
S['settings/language-danish'] = async p => { await settings(p, 'language'); await language(p, 'Dansk'); };
S['settings/language-back'] = async p => { await language(p, 'English'); };

// ---- voice ----
const joinVoice = async (p, n = 'Lounge') => {
	await guild(p); if (!await p.getByText('In voice chat').count()) {
		await item(p, n).click(); await wait(p, 1200);
		const skip = flx(p, 'relay.sound-setup.skip'); if (await skip.count()) await skip.click();
		const join = p.getByRole('button', {name: 'Join voice channel'}); if (await join.count()) await join.click().catch(() => {});
		await p.getByText('In voice chat').first().waitFor({timeout: 20000}); await wait(p, 1500);
	} else { await item(p, n).click(); await wait(p, 800); }
};
S['voice/first-join-sound-setup'] = async p => { await guild(p); await item(p, 'Lounge').click(); await flx(p, 'relay.sound-setup.skip').waitFor(); await wait(p, 700); };
S['voice/sound-setup-next'] = async p => { const n = flx(p, 'relay.sound-setup.next'); if (!await n.count()) { await settings(p, 'voice_video'); await p.getByRole('button', {name: /Guided sound setup/}).first().click(); await wait(p, 700); } await flx(p, 'relay.sound-setup.next').click(); await wait(p, 800); };
S['voice/alone'] = async p => { await joinVoice(p); };
S['voice/two-people'] = async (p, x) => { if (x.m) await joinVoice(x.m); await joinVoice(p); await wait(p, 1500); };
S['voice/controls-hover'] = async p => { await joinVoice(p); await p.mouse.move(900, 850); await wait(p, 600); };
const bar = (p, n) => p.locator(`[data-flx^="voice.voice-control-bar"]:visible`).and(p.getByRole('button', {name: n, exact: true})).first();
const showBar = async p => { await joinVoice(p); await p.mouse.move(900, 600); await p.mouse.move(905, 850); await wait(p, 400); };
for (const [k, n] of [['input', 'Input settings'], ['output', 'Output settings'], ['camera', 'Camera settings'], ['share', 'Screen share settings'], ['more', 'More options']]) S[`voice/menu-${k}`] = async p => { await showBar(p); await bar(p, n).click(); await wait(p, 700); };
S['voice/muted'] = async p => { await showBar(p); await bar(p, 'Mute').click(); await wait(p, 700); };
S['voice/unmuted'] = async p => { await showBar(p); await bar(p, 'Unmute').click(); await wait(p, 700); };
S['voice/share-picker'] = async p => { await showBar(p); await bar(p, 'Share your screen').click(); await wait(p, 1500); };
S['voice/camera'] = async p => { await showBar(p); await bar(p, 'Turn on camera').click(); await wait(p, 1500); };
S['voice/participant-menu'] = async p => { await joinVoice(p); await right(p, p.locator('[data-flx$="cursor-pointer.tile-click"]:visible').filter({hasText: 'Mira'}).or(p.getByRole('button', {name: 'Mira'}).and(p.locator('[data-flx$="tile-click"]'))).first()); };
S['voice/own-menu'] = async p => { await joinVoice(p); await right(p, p.getByRole('button', {name: 'Alex'}).and(p.locator('[data-flx$="tile-click"]')).first()); };
S['voice/focused'] = async p => { await joinVoice(p); await p.getByRole('button', {name: 'Mira'}).and(p.locator('[data-flx$="tile-click"]')).first().click(); await wait(p, 900); };
S['voice/unfocused'] = async p => { await joinVoice(p); await p.locator('[data-flx$="tile-click"]:visible').first().click(); await wait(p, 900); };
S['voice/chat-open'] = async p => { await showBar(p); await flx(p, 'voice.compact-voice-call-view.compact-call-height-toggle-button.height-toggle-pill').or(p.getByRole('button', {name: 'Show chat'})).first().click(); await wait(p, 900); };
S['voice/chat-closed'] = async p => { await showBar(p); await flx(p, 'voice.compact-voice-call-view.compact-call-height-toggle-button.height-toggle-pill').or(p.getByRole('button', {name: 'Hide chat'})).first().click(); await wait(p, 900); };
S['voice/connection-details'] = async p => { await joinVoice(p); await p.locator('[data-flx="voice.voice-connection-status.voice-connection-status-inner.focus-ring-wrapper"]:visible').click(); await wait(p, 900); };
S['voice/audio-processing'] = async p => { await joinVoice(p); await p.getByRole('button', {name: /Audio processing/}).click(); await wait(p, 900); };
S['voice/list-participant-menu'] = async p => { await joinVoice(p); await right(p, p.locator('[data-flx*="voice-participant-item"]:visible').filter({hasText: 'Mira'}).first()); };
S['voice/elsewhere'] = async p => { await joinVoice(p); await item(p, 'planning').click(); await wait(p, 900); };
S['voice/friends-active-now'] = async p => { await joinVoice(p); await home(p); await wait(p, 800); };
S['voice/switch-room'] = async p => { await joinVoice(p); await item(p, 'Workbench').click(); await wait(p, 2500); };
S['voice/left'] = async (p, x) => { for (const q of [p, x.m].filter(Boolean)) { await clean(q); const b = q.locator('[data-flx="voice.voice-connection-status.voice-connection-status-inner.control-button"]:visible').and(q.getByRole('button', {name: 'Disconnect'})); if (await b.count()) await b.first().click(); await wait(q, 1200); } };
S['voice/dm-call-incoming'] = async (p, x) => { await S['voice/left'](p, x); await home(p); await openDm(x.m, 'Alex'); await x.m.locator('[data-flx^="channel.channel-header"]').getByRole('button', {name: 'Start voice call'}).first().click(); await wait(p, 600); await x.m.locator('[role=dialog]:visible').last().getByRole('button', {name: 'Start voice call'}).click(); await p.getByRole('button', {name: /^Accept/}).waitFor({timeout: 15000}); await wait(p, 800); };
S['voice/dm-call-running'] = async p => { await p.getByRole('button', {name: /^Accept/}).click(); await flx(p, 'voice.voice-connection-status.voice-connection-status-inner.focus-ring-wrapper').waitFor({timeout: 15000}); await wait(p, 5000); };
S['voice/dm-call-ended'] = async (p, x) => { await S['voice/left'](p, x); };
