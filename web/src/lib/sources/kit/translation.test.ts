import { describe, expect, it } from 'vitest';

import { MAX_QUOTE_TEXT } from './quote';
import { plainText } from './rich-text';
import {
	feedTranslation,
	languageName,
	payloadTranslation,
	translateHint,
	translationLabel
} from './translation';

describe('languageName', () => {
	it('names a language in English', () => {
		expect(languageName('ja')).toBe('Japanese');
		expect(languageName('zh')).toBe('Chinese');
		expect(languageName('DE')).toBe('German');
		expect(languageName(' ar ')).toBe('Arabic');
	});

	it('names a language of a region or a script', () => {
		expect(languageName('pt-BR')).toBe('Brazilian Portuguese');
		// As some upstreams write it.
		expect(languageName('zh_TW')).toMatch(/Chinese/);
	});

	it('names none for a code that is no language', () => {
		for (const code of ['und', 'zxx', 'mul', 'mis', 'und-Latn']) {
			expect(languageName(code)).toBeUndefined();
		}
	});

	it('names none for what is no tag, or one nobody knows', () => {
		const odd = ['', ' ', 'j', '12', 'en us', 'ja-', '-ja', '<b>', 'qqq', 'a'.repeat(36)];
		for (const code of [...odd, undefined, null, 7, ['ja'], { code: 'ja' }]) {
			expect(languageName(code)).toBeUndefined();
		}
	});
});

describe('feedTranslation', () => {
	it('reads a translation and names its language', () => {
		expect(feedTranslation({ text: ' Hello\nthere ', source_language: 'ja' })).toEqual({
			text: [{ type: 'paragraph', spans: [{ text: 'Hello\nthere' }] }],
			code: 'ja',
			language: 'Japanese'
		});
		expect(feedTranslation({ text: 'Hi', source_language: 'pt_BR' })).toMatchObject({
			code: 'pt-BR',
			language: 'Brazilian Portuguese'
		});
	});

	it('keeps formatted text, and only its safe links', () => {
		const translation = feedTranslation({
			text: [
				{ text: 'Read ' },
				{ text: 'this', link: 'https://example.com/a' },
				{ text: ' and ' },
				{ text: 'that', link: 'javascript:alert(1)' }
			]
		});
		expect(translation?.text).toEqual([
			{
				type: 'paragraph',
				spans: [
					{ text: 'Read ' },
					{ text: 'this', link: 'https://example.com/a' },
					{ text: ' and that' }
				]
			}
		]);
	});

	it('leaves out a language it cannot name', () => {
		for (const source_language of ['und', 'nonsense!', '', 7, null]) {
			const translation = feedTranslation({ text: 'Hi', source_language } as never);
			expect(translation).toEqual({ text: [{ type: 'paragraph', spans: [{ text: 'Hi' }] }] });
		}
	});

	it('is none without text, or from what is no object', () => {
		for (const value of [
			undefined,
			null,
			'Hello',
			7,
			['Hello'],
			{},
			{ source_language: 'ja' },
			{ text: '  ', source_language: 'ja' },
			{ text: [] },
			{ text: 7 }
		]) {
			expect(feedTranslation(value as never)).toBeUndefined();
		}
	});

	it('cuts a long text short', () => {
		const translation = feedTranslation({ text: 'word '.repeat(400) }, MAX_QUOTE_TEXT);
		const text = plainText(translation!.text);
		expect(text.length).toBeLessThanOrEqual(MAX_QUOTE_TEXT);
		expect(text.endsWith('…')).toBe(true);
	});
});

describe('translationLabel', () => {
	it('names the language the text was written in, when it is known', () => {
		expect(translationLabel([{ language: 'Japanese' }])).toBe('Translated from Japanese');
		expect(translationLabel([{}])).toBe('Translated');
		expect(translationLabel([])).toBe('Translated');
	});

	it('names each language of several texts once, in their order', () => {
		const [ja, de, ko] = ['Japanese', 'German', 'Korean'].map((language) => ({ language }));
		expect(translationLabel([ja!, de!])).toBe('Translated from Japanese and German');
		expect(translationLabel([ja!, {}, ja!, de!])).toBe('Translated from Japanese and German');
		expect(translationLabel([de!, ja!, ko!])).toBe('Translated from German, Japanese, and Korean');
	});
});

describe('translateHint', () => {
	it('says what a shown translation is of, and what a press brings back', () => {
		expect(translateHint(true, [{ language: 'Japanese' }])).toBe(
			'Translated from Japanese · Show original'
		);
		expect(translateHint(true, [{}])).toBe('Translated · Show original');
	});

	it('says what a press shows while the text shows as written', () => {
		expect(translateHint(false, [{ language: 'Japanese' }])).toBe('Show translation');
	});
});

describe('payloadTranslation', () => {
	it('reads the translation field of an object payload', () => {
		expect(payloadTranslation({ translation: { text: 'Hi', source_language: 'ko' } })).toEqual({
			text: [{ type: 'paragraph', spans: [{ text: 'Hi' }] }],
			code: 'ko',
			language: 'Korean'
		});
		expect(payloadTranslation({ text: 'Hi' })).toBeUndefined();
		expect(payloadTranslation('Hi')).toBeUndefined();
		expect(payloadTranslation(null)).toBeUndefined();
	});
});
