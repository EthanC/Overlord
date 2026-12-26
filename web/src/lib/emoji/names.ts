// The English names of emoji, as Unicode's CLDR has them ("party popper", "thumbs up: medium skin
// tone"), for the tooltip of an emoji in a text (`EmojiTooltip.svelte`). `names.json` is written
// by `scripts/emoji-names.js`; it is a download of its own (22 KB as sent), made when the first
// emoji is pointed at.

/** How `names.json` names an emoji: its code points, without the U+FE0F a text may leave out. */
export function emojiKey(emoji: string): string {
	return Array.from(emoji, (character) => character.codePointAt(0)!.toString(16))
		.filter((point) => point !== 'fe0f')
		.join('-');
}

/** The emoji's name; `undefined` for one that has none, or when the names could not be loaded. */
export async function emojiName(emoji: string): Promise<string | undefined> {
	try {
		const names: Record<string, string> = (await import('./names.json')).default;
		return names[emojiKey(emoji)];
	} catch {
		return undefined;
	}
}
