// Emoji as Twemoji pictures (https://github.com/jdecked/twemoji, `@twemoji/api`): text is cut
// into runs of plain text and emoji, each emoji with the URL of its SVG. `EmojiText.svelte`
// renders the runs, so every text surface shows the same emoji on every system. Nothing is
// injected as HTML: the text stays text and each emoji is an <img> whose `alt` is the emoji.

import twemoji from '@twemoji/api';

/** An emoji in a run of text: the characters and the picture that shows them. */
export interface Emoji {
	text: string;
	src: string;
}

/** A run of plain text, or one emoji. */
export type EmojiPart = string | Emoji;

/**
 * Where the SVGs come from: jsDelivr's copy of the fork's `assets/`, pinned to the version of
 * `@twemoji/api` (its regular expression knows exactly the emoji that version draws).
 */
export const EMOJI_BASE = `${twemoji.base}svg/`;

/** How many cut texts are kept, so rows scrolled back into view are not cut again. */
const CACHE_SIZE = 500;

const ZWJ = '‍';
const VARIATION_SELECTOR = /️/g;
/** Every emoji has a character outside ASCII (keycaps end in U+20E3). */
const NON_ASCII = /[\u0080-￿]/;

const cache = new Map<string, readonly EmojiPart[]>();

/**
 * The SVG for an emoji as `@twemoji/api` matches it, named by its code points the way the fork
 * names its files: without U+FE0F unless the emoji is a ZWJ sequence. `undefined` for a match
 * with no picture (a lone U+FE0F).
 */
export function emojiSrc(emoji: string): string | undefined {
	const id = twemoji.convert.toCodePoint(
		emoji.includes(ZWJ) ? emoji : emoji.replace(VARIATION_SELECTOR, '')
	);
	return id ? `${EMOJI_BASE}${id}.svg` : undefined;
}

/**
 * Cuts a text into plain runs and emoji, in order. A text without emoji is one run (none when
 * empty); adjacent plain text is one run.
 */
export function emojiParts(text: string): readonly EmojiPart[] {
	if (!NON_ASCII.test(text)) return text ? [text] : [];
	const cached = cache.get(text);
	if (cached) {
		// Most recently used last, so the oldest is evicted first.
		cache.delete(text);
		cache.set(text, cached);
		return cached;
	}

	const parts: EmojiPart[] = [];
	let plain = '';
	let end = 0;
	twemoji.replace(text, (match: string, ...rest: unknown[]) => {
		// The arguments end with the offset and the whole text, after any groups.
		const offset = rest.at(-2) as number;
		plain += text.slice(end, offset);
		end = offset + match.length;
		const src = emojiSrc(match);
		if (src) {
			if (plain) parts.push(plain);
			plain = '';
			parts.push({ text: match, src });
		} else {
			plain += match;
		}
		return match;
	});
	plain += text.slice(end);
	if (plain) parts.push(plain);

	cache.set(text, parts);
	if (cache.size > CACHE_SIZE) cache.delete(cache.keys().next().value as string);
	return parts;
}
