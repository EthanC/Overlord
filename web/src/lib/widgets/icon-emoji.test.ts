import { describe, expect, it } from 'vitest';

import {
	emojiIconName,
	emojiIn,
	iconEmoji,
	searchEmoji,
	WIDGET_EMOJI,
	withoutEmoji
} from './icon-emoji';
import { widgetIcon } from './icons';

describe('emoji icons', () => {
	it('stores an emoji as its code points', () => {
		expect(emojiIconName('🚀')).toBe('emoji-1f680');
		expect(emojiIconName(' ❤️ ')).toBe('emoji-2764-fe0f');
		expect(emojiIconName('🏳️‍🌈')).toBe('emoji-1f3f3-fe0f-200d-1f308');
	});

	it('refuses anything but one emoji', () => {
		expect(emojiIconName('')).toBeUndefined();
		expect(emojiIconName('rocket')).toBeUndefined();
		expect(emojiIconName('🚀🚀')).toBeUndefined();
		expect(emojiIconName('🚀 go')).toBeUndefined();
	});

	it('reads the emoji back from its name', () => {
		for (const entry of WIDGET_EMOJI) {
			expect(iconEmoji(emojiIconName(entry.emoji) as string)).toBe(entry.emoji);
		}
		expect(iconEmoji('rocket')).toBeUndefined();
		expect(iconEmoji('emoji-')).toBeUndefined();
		expect(iconEmoji('emoji-zz')).toBeUndefined();
		expect(iconEmoji('emoji-41')).toBeUndefined();
		expect(iconEmoji('emoji-1f680-1f680')).toBeUndefined();
		expect(iconEmoji('emoji-ffffffff')).toBeUndefined();
	});

	it('has unique emoji whose names the server accepts and no Lucide icon shares', () => {
		const names = WIDGET_EMOJI.map((entry) => emojiIconName(entry.emoji));
		expect(new Set(names).size).toBe(names.length);
		for (const name of names) {
			expect(name).toMatch(/^[a-z0-9][a-z0-9-]{0,63}$/);
			expect(widgetIcon(name as string)).toBeUndefined();
		}
	});

	it('finds the emoji in a search', () => {
		expect(emojiIn('🚀 rocket 🔥🚀')).toEqual(['🚀', '🔥']);
		expect(emojiIn('rocket')).toEqual([]);
		expect(withoutEmoji('🚀 rocket 🔥').trim()).toBe('rocket');
	});

	it('matches every word of the query against names and keywords', () => {
		expect(searchEmoji('').length).toBe(WIDGET_EMOJI.length);
		expect(searchEmoji('ROCKET').map((e) => e.emoji)).toEqual(['🚀']);
		expect(searchEmoji('chart up').map((e) => e.emoji)).toEqual(['📈']);
		expect(searchEmoji('zzz')).toEqual([]);
	});
});
