// Answers cases with the source's own emoji code. Everything that is not in `real` of run.mjs is answered by `around`
// there or does nothing.
import Emoji from '@app/features/emoji/state/Emoji';
import EmojiPicker from '@app/features/emoji/state/EmojiPicker';
import * as Usage from '@app/features/emoji/state/UsageFrecency';
import {fields, guildList} from 'around';

const wire = (usage: any) =>
	Object.fromEntries(
		Object.entries<any>(usage).map(([key, s]) => [
			key,
			{count: s[0], lastUsedMs: BigInt(s[1]), score: 0, recentUsesMs: s[2].map(BigInt)},
		]),
	);
const plain = (usage: any) =>
	Object.fromEntries(
		Object.entries<any>(usage).map(([key, s]) => [
			key,
			[s.count, Number(s.lastUsedMs), s.score, s.recentUsesMs.map(Number)],
		]),
	);
const message = (m: any) => ({
	usage: wire(m.usage),
	reactionUsage: wire(m.reactionUsage),
	favoriteEmojiIds: m.favorites,
	collapsedCategoryIds: m.collapsed,
});
const said = (m: any) => [plain(m.usage), plain(m.reactionUsage), m.favoriteEmojiIds, m.collapsedCategoryIds];
const pick = (emoji: any) => [emoji.name, emoji.uniqueName, emoji.id ?? null];

export function sync({local, incoming, uses, reactions}: any) {
	const field = fields.emojiPicker;
	const picker = EmojiPicker as any;
	picker.pendingEmojiUses = Usage.sanitizePendingUses(uses);
	picker.pendingReactionUses = Usage.sanitizePendingUses(reactions);
	const [here, there] = [message(local), message(incoming)];
	const answer: Array<unknown> = [
		said(field.mergeRemote(here, there)),
		said(field.rebaseUnsaved(here, there)),
		said(field.mergeSettled(here, there)),
	];
	field.applyMessage(picker, there);
	answer.push(said(field.toMessage(picker)));
	field.onPushed(picker, there);
	answer.push([picker.pendingEmojiUses, picker.pendingReactionUses].map((all) => all.map((use: any) => [use.key, use.at])));
	return answer;
}

export function rank({usage, now, formula}: any) {
	const map = Object.fromEntries(Object.entries<any>(usage).map(([key, s]) => [key, {count: s[0], recentUses: s[2]}]));
	const ranking = Usage.rankUsageMap(map, now, 1, formula, Usage.normalizePlainUsageKey);
	return [ranking.rankedKeys, [...ranking.scoreByIdentity], [...ranking.rankByIdentity]].map((all, index) =>
		index === 0 ? all : (all as Array<[string, number]>).sort((a, b) => (a[0] < b[0] ? -1 : 1)),
	);
}

export function store({guilds, here, picker, queries, skin, shortcodes}: any) {
	guildList.guilds = guilds.map(({id}: any) => ({id}));
	Emoji.handleGatewayReady({guilds});
	(EmojiPicker as any).pendingEmojiUses = (EmojiPicker as any).pendingReactionUses = [];
	fields.emojiPicker.applyMessage(EmojiPicker, message(picker));
	Emoji.setSkinTone(skin);
	const channel = here ? ({guildId: here, id: '5'} as any) : null;
	const all = Emoji.getAllEmojis(channel);
	return [
		all.slice(-60).map(pick),
		all.length,
		queries.map((query: string) => Emoji.search(channel, query).map(pick)),
		queries.map((query: string) => Emoji.search(channel, query, 7, {history: 'reaction'}).map(pick)),
		here ? queries.map((query: string) => Emoji.searchForRoleIcon(here, query).map(pick)) : [],
		Emoji.getQuickReactionEmojis(channel, 9).map(pick),
		EmojiPicker.getFrecentEmojis(all).map(pick),
		EmojiPicker.getFavoriteEmojis(all).map(pick),
		all.filter((_, index) => index % 97 === 0).map((emoji) => Emoji.getEmojiMarkdown(emoji)),
		shortcodes.map((name: string) => Emoji.findCustomEmojiForShortcode(channel, name)?.id ?? null),
	];
}
export {default as UnicodeEmojis} from '@app/features/expressions/utils/UnicodeEmojis';
