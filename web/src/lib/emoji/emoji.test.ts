import { describe, expect, it } from 'vitest';

import { EMOJI_BASE, emojiParts, emojiSrc } from './emoji';

const svg = (id: string) => `${EMOJI_BASE}${id}.svg`;

describe('EMOJI_BASE', () => {
	it('points at the SVGs of the jdecked fork', () => {
		expect(EMOJI_BASE).toMatch(
			/^https:\/\/cdn\.jsdelivr\.net\/gh\/jdecked\/twemoji@[\d.]+\/assets\/svg\/$/
		);
	});
});

describe('emojiSrc', () => {
	it('names a single emoji by its code point', () => {
		expect(emojiSrc('😀')).toBe(svg('1f600'));
	});

	it('drops U+FE0F outside ZWJ sequences', () => {
		expect(emojiSrc('❤️')).toBe(svg('2764'));
		expect(emojiSrc('#️⃣')).toBe(svg('23-20e3'));
	});

	it('keeps U+FE0F in ZWJ sequences', () => {
		expect(emojiSrc('🏳️‍🌈')).toBe(svg('1f3f3-fe0f-200d-1f308'));
	});

	it('has no picture for a lone variation selector', () => {
		expect(emojiSrc('️')).toBeUndefined();
	});
});

describe('emojiParts', () => {
	it('keeps text without emoji as one run', () => {
		expect(emojiParts('Hello, world')).toEqual(['Hello, world']);
		expect(emojiParts('Grüße — “quoted”')).toEqual(['Grüße — “quoted”']);
		expect(emojiParts('')).toEqual([]);
	});

	it('cuts text around emoji', () => {
		expect(emojiParts('Ship it 🚀 now')).toEqual([
			'Ship it ',
			{ text: '🚀', src: svg('1f680') },
			' now'
		]);
	});

	it('keeps adjacent emoji apart', () => {
		expect(emojiParts('🔥🔥')).toEqual([
			{ text: '🔥', src: svg('1f525') },
			{ text: '🔥', src: svg('1f525') }
		]);
	});

	it('matches skin tones, ZWJ sequences, flags and keycaps whole', () => {
		expect(emojiParts('👍🏽')).toEqual([{ text: '👍🏽', src: svg('1f44d-1f3fd') }]);
		expect(emojiParts('👩‍💻')).toEqual([{ text: '👩‍💻', src: svg('1f469-200d-1f4bb') }]);
		expect(emojiParts('🇳🇱')).toEqual([{ text: '🇳🇱', src: svg('1f1f3-1f1f1') }]);
		expect(emojiParts('1️⃣')).toEqual([{ text: '1️⃣', src: svg('31-20e3') }]);
	});

	it('leaves text-style symbols as text', () => {
		expect(emojiParts('© 2026 ™')).toEqual(['© 2026 ™']);
		expect(emojiParts('#1')).toEqual(['#1']);
	});

	it('keeps a lone variation selector in the text', () => {
		expect(emojiParts('a️b')).toEqual(['a️b']);
	});

	it('returns the same parts for the same text', () => {
		expect(emojiParts('cache 🎉')).toBe(emojiParts('cache 🎉'));
	});
});
