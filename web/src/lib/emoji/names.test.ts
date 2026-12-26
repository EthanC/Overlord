import { describe, expect, it } from 'vitest';

import { WIDGET_EMOJI } from '#lib/widgets/icon-emoji.ts';
import { emojiName } from './names';

describe('emojiName', () => {
	it.each([
		['🎉', 'party popper'],
		['👍🏽', 'thumbs up: medium skin tone'],
		['👩‍💻', 'woman technologist'],
		['🇳🇱', 'flag: Netherlands'],
		['#️⃣', 'keycap: #']
	])('names %s', async (emoji, name) => {
		expect(await emojiName(emoji)).toBe(name);
	});

	it('names an emoji with or without its variation selector', async () => {
		expect(await emojiName('\u2764\uFE0F')).toBe('red heart');
		expect(await emojiName('\u2764')).toBe('red heart');
	});

	it('has no name for what is no emoji', async () => {
		expect(await emojiName('a')).toBeUndefined();
	});

	it('names every emoji the icon picker offers', async () => {
		const names = await Promise.all(WIDGET_EMOJI.map(({ emoji }) => emojiName(emoji)));
		expect(WIDGET_EMOJI.filter((_, index) => !names[index])).toEqual([]);
	});
});
