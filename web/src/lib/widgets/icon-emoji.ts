// Emoji a widget can use as its icon (`widgets.icon`), drawn as Twemoji pictures. An emoji
// icon is stored as `emoji-` and the emoji's code points in lowercase hex joined by `-`
// (`emoji-1f680` for 🚀), which fits the server's icon names (kebab-case, at most 64
// characters). Any single emoji works: the picker offers the set below and any emoji typed
// into its search.

import { emojiParts } from '#lib/emoji/emoji.ts';

export interface WidgetEmoji {
	emoji: string;
	/** Its name, shown in the tooltip and searched. */
	name: string;
	/** More words the search matches. */
	keywords?: string;
}

const PREFIX = 'emoji-';
/** Must match `MAX_ICON_CHARS` in `server/src/api/widgets.rs`. */
const MAX_ICON_NAME = 64;

/** The emoji the picker offers, in the order it shows them. */
export const WIDGET_EMOJI: readonly WidgetEmoji[] = [
	{ emoji: '📰', name: 'newspaper', keywords: 'news' },
	{ emoji: '📣', name: 'megaphone', keywords: 'announcement' },
	{ emoji: '🔔', name: 'bell', keywords: 'notification alert' },
	{ emoji: '📬', name: 'mailbox', keywords: 'inbox mail' },
	{ emoji: '✉️', name: 'envelope', keywords: 'mail email' },
	{ emoji: '💬', name: 'speech balloon', keywords: 'chat message comment' },
	{ emoji: '🗨️', name: 'left speech bubble', keywords: 'chat message' },
	{ emoji: '🧵', name: 'thread' },
	{ emoji: '📌', name: 'pushpin', keywords: 'pin' },
	{ emoji: '📍', name: 'round pushpin', keywords: 'pin location' },
	{ emoji: '🔖', name: 'bookmark' },
	{ emoji: '🏷️', name: 'label', keywords: 'tag' },
	{ emoji: '⭐', name: 'star', keywords: 'favorite' },
	{ emoji: '🌟', name: 'glowing star' },
	{ emoji: '✨', name: 'sparkles' },
	{ emoji: '🔥', name: 'fire', keywords: 'hot trending flame' },
	{ emoji: '⚡', name: 'high voltage', keywords: 'lightning zap fast' },
	{ emoji: '💥', name: 'collision', keywords: 'boom' },
	{ emoji: '🚀', name: 'rocket', keywords: 'launch space' },
	{ emoji: '🎯', name: 'direct hit', keywords: 'target goal' },
	{ emoji: '🏆', name: 'trophy', keywords: 'win award' },
	{ emoji: '🥇', name: 'first place medal', keywords: 'gold' },
	{ emoji: '🎉', name: 'party popper', keywords: 'celebration' },
	{ emoji: '🎁', name: 'wrapped gift', keywords: 'present' },
	{ emoji: '❤️', name: 'red heart', keywords: 'love like' },
	{ emoji: '💜', name: 'purple heart', keywords: 'love' },
	{ emoji: '💙', name: 'blue heart', keywords: 'love' },
	{ emoji: '💚', name: 'green heart', keywords: 'love' },
	{ emoji: '👍', name: 'thumbs up', keywords: 'like yes' },
	{ emoji: '👀', name: 'eyes', keywords: 'watch look' },
	{ emoji: '👋', name: 'waving hand', keywords: 'hello' },
	{ emoji: '🙌', name: 'raising hands', keywords: 'celebration' },
	{ emoji: '💡', name: 'light bulb', keywords: 'idea' },
	{ emoji: '🧠', name: 'brain', keywords: 'mind smart' },
	{ emoji: '🤖', name: 'robot', keywords: 'bot ai' },
	{ emoji: '👾', name: 'alien monster', keywords: 'game' },
	{ emoji: '👻', name: 'ghost' },
	{ emoji: '💀', name: 'skull' },
	{ emoji: '😀', name: 'grinning face', keywords: 'smile happy' },
	{ emoji: '😂', name: 'face with tears of joy', keywords: 'laugh funny lol' },
	{ emoji: '😎', name: 'smiling face with sunglasses', keywords: 'cool' },
	{ emoji: '🤔', name: 'thinking face', keywords: 'hmm' },
	{ emoji: '😱', name: 'face screaming in fear', keywords: 'shock' },
	{ emoji: '🥳', name: 'partying face', keywords: 'celebration' },
	{ emoji: '🤯', name: 'exploding head', keywords: 'mind blown' },
	{ emoji: '🫡', name: 'saluting face' },
	{ emoji: '🧑‍💻', name: 'technologist', keywords: 'developer coder computer' },
	{ emoji: '👥', name: 'busts in silhouette', keywords: 'people users group' },
	{ emoji: '🗣️', name: 'speaking head', keywords: 'talk voice' },
	{ emoji: '📈', name: 'chart increasing', keywords: 'graph trending up stocks' },
	{ emoji: '📉', name: 'chart decreasing', keywords: 'graph down stocks' },
	{ emoji: '📊', name: 'bar chart', keywords: 'graph stats' },
	{ emoji: '💹', name: 'chart increasing with yen', keywords: 'stocks market' },
	{ emoji: '💰', name: 'money bag', keywords: 'dollar cash' },
	{ emoji: '💵', name: 'dollar banknote', keywords: 'money cash' },
	{ emoji: '🪙', name: 'coin', keywords: 'money crypto' },
	{ emoji: '💎', name: 'gem stone', keywords: 'diamond' },
	{ emoji: '🏦', name: 'bank', keywords: 'finance' },
	{ emoji: '🛒', name: 'shopping cart', keywords: 'shop buy' },
	{ emoji: '📦', name: 'package', keywords: 'box delivery' },
	{ emoji: '💼', name: 'briefcase', keywords: 'work business' },
	{ emoji: '🗂️', name: 'card index dividers', keywords: 'folder' },
	{ emoji: '📁', name: 'file folder', keywords: 'folder' },
	{ emoji: '📝', name: 'memo', keywords: 'note write' },
	{ emoji: '📋', name: 'clipboard', keywords: 'list' },
	{ emoji: '✅', name: 'check mark button', keywords: 'done todo yes' },
	{ emoji: '❌', name: 'cross mark', keywords: 'no' },
	{ emoji: '⚠️', name: 'warning', keywords: 'alert caution' },
	{ emoji: '🚨', name: 'police car light', keywords: 'alert siren emergency' },
	{ emoji: '🛑', name: 'stop sign' },
	{ emoji: '❓', name: 'question mark' },
	{ emoji: '❗', name: 'exclamation mark' },
	{ emoji: '📅', name: 'calendar', keywords: 'date' },
	{ emoji: '⏰', name: 'alarm clock', keywords: 'time' },
	{ emoji: '⏳', name: 'hourglass', keywords: 'time wait' },
	{ emoji: '🕹️', name: 'joystick', keywords: 'game' },
	{ emoji: '🎮', name: 'video game', keywords: 'controller gaming' },
	{ emoji: '🎲', name: 'game die', keywords: 'dice random' },
	{ emoji: '♟️', name: 'chess pawn' },
	{ emoji: '🎵', name: 'musical note', keywords: 'music song' },
	{ emoji: '🎧', name: 'headphone', keywords: 'music audio podcast' },
	{ emoji: '🎙️', name: 'studio microphone', keywords: 'podcast mic' },
	{ emoji: '🎬', name: 'clapper board', keywords: 'movie film' },
	{ emoji: '🍿', name: 'popcorn', keywords: 'movie' },
	{ emoji: '📺', name: 'television', keywords: 'tv' },
	{ emoji: '📷', name: 'camera', keywords: 'photo' },
	{ emoji: '🖼️', name: 'framed picture', keywords: 'image art' },
	{ emoji: '🎨', name: 'artist palette', keywords: 'art design' },
	{ emoji: '📚', name: 'books', keywords: 'read library' },
	{ emoji: '📖', name: 'open book', keywords: 'read' },
	{ emoji: '🎓', name: 'graduation cap', keywords: 'school education' },
	{ emoji: '🔬', name: 'microscope', keywords: 'science' },
	{ emoji: '🧪', name: 'test tube', keywords: 'science experiment lab' },
	{ emoji: '🔭', name: 'telescope', keywords: 'space astronomy' },
	{ emoji: '💻', name: 'laptop', keywords: 'computer' },
	{ emoji: '🖥️', name: 'desktop computer' },
	{ emoji: '⌨️', name: 'keyboard' },
	{ emoji: '📱', name: 'mobile phone', keywords: 'smartphone' },
	{ emoji: '🛰️', name: 'satellite', keywords: 'space' },
	{ emoji: '📡', name: 'satellite antenna', keywords: 'signal radio' },
	{ emoji: '🌐', name: 'globe with meridians', keywords: 'web internet world' },
	{ emoji: '🔗', name: 'link' },
	{ emoji: '🔍', name: 'magnifying glass', keywords: 'search' },
	{ emoji: '🔒', name: 'locked', keywords: 'lock security' },
	{ emoji: '🔑', name: 'key' },
	{ emoji: '🛡️', name: 'shield', keywords: 'security' },
	{ emoji: '🐛', name: 'bug' },
	{ emoji: '🛠️', name: 'hammer and wrench', keywords: 'tools build' },
	{ emoji: '⚙️', name: 'gear', keywords: 'settings' },
	{ emoji: '🧩', name: 'puzzle piece' },
	{ emoji: '🧭', name: 'compass', keywords: 'navigation' },
	{ emoji: '🗺️', name: 'world map', keywords: 'travel' },
	{ emoji: '🌍', name: 'globe showing europe africa', keywords: 'world earth' },
	{ emoji: '🌎', name: 'globe showing americas', keywords: 'world earth' },
	{ emoji: '🌏', name: 'globe showing asia australia', keywords: 'world earth' },
	{ emoji: '🏠', name: 'house', keywords: 'home' },
	{ emoji: '🏙️', name: 'cityscape', keywords: 'city' },
	{ emoji: '✈️', name: 'airplane', keywords: 'plane travel flight' },
	{ emoji: '🚗', name: 'automobile', keywords: 'car' },
	{ emoji: '🚆', name: 'train' },
	{ emoji: '🚲', name: 'bicycle', keywords: 'bike' },
	{ emoji: '⛵', name: 'sailboat', keywords: 'boat' },
	{ emoji: '☀️', name: 'sun', keywords: 'weather sunny' },
	{ emoji: '⛅', name: 'sun behind cloud', keywords: 'weather' },
	{ emoji: '🌧️', name: 'cloud with rain', keywords: 'weather' },
	{ emoji: '⛈️', name: 'cloud with lightning and rain', keywords: 'weather storm' },
	{ emoji: '❄️', name: 'snowflake', keywords: 'weather cold winter' },
	{ emoji: '🌈', name: 'rainbow', keywords: 'weather' },
	{ emoji: '🌙', name: 'crescent moon', keywords: 'night' },
	{ emoji: '🌡️', name: 'thermometer', keywords: 'temperature weather' },
	{ emoji: '🌊', name: 'water wave', keywords: 'ocean sea' },
	{ emoji: '🌱', name: 'seedling', keywords: 'plant growth' },
	{ emoji: '🌲', name: 'evergreen tree', keywords: 'nature forest' },
	{ emoji: '🌸', name: 'cherry blossom', keywords: 'flower' },
	{ emoji: '🍀', name: 'four leaf clover', keywords: 'luck' },
	{ emoji: '🐶', name: 'dog face', keywords: 'pet animal' },
	{ emoji: '🐱', name: 'cat face', keywords: 'pet animal' },
	{ emoji: '🦊', name: 'fox', keywords: 'animal' },
	{ emoji: '🐼', name: 'panda', keywords: 'animal' },
	{ emoji: '🦄', name: 'unicorn', keywords: 'animal' },
	{ emoji: '🐙', name: 'octopus', keywords: 'animal' },
	{ emoji: '🦋', name: 'butterfly', keywords: 'animal' },
	{ emoji: '🐝', name: 'honeybee', keywords: 'bee animal' },
	{ emoji: '🦀', name: 'crab', keywords: 'rust animal' },
	{ emoji: '🐍', name: 'snake', keywords: 'python animal' },
	{ emoji: '🐦', name: 'bird', keywords: 'animal' },
	{ emoji: '☕', name: 'hot beverage', keywords: 'coffee tea' },
	{ emoji: '🍕', name: 'pizza', keywords: 'food' },
	{ emoji: '🍔', name: 'hamburger', keywords: 'food burger' },
	{ emoji: '🍎', name: 'red apple', keywords: 'food fruit' },
	{ emoji: '🍺', name: 'beer mug', keywords: 'drink' },
	{ emoji: '⚽', name: 'soccer ball', keywords: 'football sport' },
	{ emoji: '🏀', name: 'basketball', keywords: 'sport' },
	{ emoji: '🏈', name: 'american football', keywords: 'sport' },
	{ emoji: '⚾', name: 'baseball', keywords: 'sport' },
	{ emoji: '🎾', name: 'tennis', keywords: 'sport' },
	{ emoji: '🏎️', name: 'racing car', keywords: 'sport formula' },
	{ emoji: '🏁', name: 'chequered flag', keywords: 'finish race' },
	{ emoji: '🚩', name: 'triangular flag', keywords: 'flag' },
	{ emoji: '🏳️‍🌈', name: 'rainbow flag', keywords: 'pride' },
	{ emoji: '💯', name: 'hundred points', keywords: 'perfect score' },
	{ emoji: '🆕', name: 'new button' },
	{ emoji: '🔴', name: 'red circle', keywords: 'live record' },
	{ emoji: '🟢', name: 'green circle', keywords: 'online' },
	{ emoji: '🔵', name: 'blue circle' },
	{ emoji: '🟡', name: 'yellow circle' },
	{ emoji: '♻️', name: 'recycling symbol', keywords: 'refresh' },
	{ emoji: '🔄', name: 'counterclockwise arrows button', keywords: 'refresh sync' }
];

/** The icon name that stores `emoji`, or `undefined` unless it is one emoji that fits. */
export function emojiIconName(emoji: string): string | undefined {
	const parts = emojiParts(emoji.trim());
	const [part] = parts;
	if (parts.length !== 1 || part === undefined || typeof part === 'string') return undefined;
	const codePoints = Array.from(part.text, (char) => (char.codePointAt(0) as number).toString(16));
	const name = PREFIX + codePoints.join('-');
	return name.length <= MAX_ICON_NAME ? name : undefined;
}

/** The emoji an icon name stores, or `undefined` when it names no emoji. */
export function iconEmoji(name: string): string | undefined {
	if (!name.startsWith(PREFIX)) return undefined;
	const hex = name.slice(PREFIX.length).split('-');
	if (!hex.every((part) => /^[0-9a-f]{1,6}$/.test(part))) return undefined;
	const codePoints = hex.map((part) => parseInt(part, 16));
	if (codePoints.some((point) => point > 0x10ffff)) return undefined;
	const emoji = String.fromCodePoint(...codePoints);
	return emojiIconName(emoji) === name ? emoji : undefined;
}

/** The distinct single emoji in `text` that fit an icon name, in order. */
export function emojiIn(text: string): string[] {
	const found = new Set<string>();
	for (const part of emojiParts(text)) {
		if (typeof part !== 'string' && emojiIconName(part.text)) found.add(part.text);
	}
	return [...found];
}

/** `text` without its emoji. */
export function withoutEmoji(text: string): string {
	return emojiParts(text)
		.filter((part) => typeof part === 'string')
		.join(' ');
}

/** Emoji whose name or keywords contain every word of `query` (case-insensitive). */
export function searchEmoji(
	query: string,
	emoji: readonly WidgetEmoji[] = WIDGET_EMOJI
): WidgetEmoji[] {
	const words = query
		.toLowerCase()
		.split(/[\s-]+/)
		.filter(Boolean);
	return emoji.filter((entry) => {
		const text = `${entry.name} ${entry.keywords ?? ''}`;
		return words.every((word) => text.includes(word));
	});
}
