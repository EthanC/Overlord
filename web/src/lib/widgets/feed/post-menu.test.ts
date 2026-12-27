import { describe, expect, it } from 'vitest';

import type { FeedItem, JsonValue } from '#lib/api/types.ts';
import { postCopy, rowIdAt } from './post-menu';

const item = (payload: FeedItem['payload']): FeedItem => ({
	id: 1,
	external_id: 'e1',
	published_at: '2026-01-01T00:00:00Z',
	payload
});

describe('postCopy', () => {
	it('takes the link and the plain text', () => {
		expect(postCopy(item({ url: ' https://x.com/a/status/1 ', body: 'Hello' }))).toEqual({
			link: 'https://x.com/a/status/1',
			text: 'Hello'
		});
	});

	it('reads the link from `link` or `href` and drops unsafe ones', () => {
		expect(postCopy(item({ link: 'https://a.example' })).link).toBe('https://a.example');
		expect(postCopy(item({ href: 'https://b.example' })).link).toBe('https://b.example');
		expect(postCopy(item({ url: 'javascript:alert(1)' })).link).toBeUndefined();
	});

	it('drops the formatting and puts paragraphs apart', () => {
		const body: JsonValue = [
			{ type: 'paragraph', spans: [{ text: 'Read ' }, { text: 'this', bold: true }] },
			{ type: 'list', items: [[{ type: 'paragraph', spans: [{ text: 'one' }] }]] },
			{ type: 'code', text: 'let x = 1;' }
		];
		expect(postCopy(item({ body })).text).toBe('Read this\n\none\n\nlet x = 1;');
	});

	it('takes the text the post shows: its translation, or the text as written', () => {
		const post = item({
			body: 'こんにちは',
			translation: { text: 'Hello', source_language: 'ja' }
		});
		expect(postCopy(post, true).text).toBe('Hello');
		expect(postCopy(post, false).text).toBe('こんにちは');
		// As written unless told the translation shows.
		expect(postCopy(post).text).toBe('こんにちは');
	});

	it('takes the text as written where no translation shows', () => {
		// A post without one.
		expect(postCopy(item({ body: 'Hello' }), true).text).toBe('Hello');
		// One that is empty, or no translation at all.
		expect(postCopy(item({ body: 'Hallo', translation: { text: ' ' } }), true).text).toBe('Hallo');
		expect(postCopy(item({ body: 'Hallo', translation: 'Hello' }), true).text).toBe('Hallo');
		// A translation stands in for a text: without one there is nothing to copy.
		expect(postCopy(item({ translation: { text: 'Hello' } }), true).text).toBe('');
	});

	it('puts the paragraphs of a translation apart too', () => {
		const translation: JsonValue = {
			text: [
				{ type: 'paragraph', spans: [{ text: 'One ' }, { text: 'two', bold: true }] },
				{ type: 'paragraph', spans: [{ text: 'Three' }] }
			]
		};
		expect(postCopy(item({ body: 'Eins zwei\n\nDrei', translation }), true).text).toBe(
			'One two\n\nThree'
		);
	});

	it('has no text or link for a media-only post', () => {
		expect(postCopy(item({ media: [] }))).toEqual({ text: '' });
		expect(postCopy(item('not a record'))).toEqual({ text: '' });
	});
});

describe('rowIdAt', () => {
	const list = document.createElement('ol');
	list.innerHTML = '<li data-id="42"><p>Hi <b>there</b> <a href="#"><i>x</i></a></p></li>';
	const outside = document.createElement('li');
	outside.dataset.id = '7';

	it('finds the row holding the target', () => {
		expect(rowIdAt(list.querySelector('b'), list)).toBe(42);
		expect(rowIdAt(list.querySelector('li'), list)).toBe(42);
	});

	it('leaves links to the browser, and what is in them', () => {
		expect(rowIdAt(list.querySelector('a'), list)).toBeNull();
		expect(rowIdAt(list.querySelector('i'), list)).toBeNull();
	});

	it('leaves pictures and videos to the browser, but not emoji', () => {
		const row = document.createElement('ol');
		row.innerHTML =
			'<li data-id="3"><button><img id="a"></button><video id="b"></video><p><img id="c" data-emoji="🚀"></p></li>';
		expect(rowIdAt(row.querySelector('#a'), row)).toBeNull();
		expect(rowIdAt(row.querySelector('#b'), row)).toBeNull();
		expect(rowIdAt(row.querySelector('button'), row)).toBe(3);
		expect(rowIdAt(row.querySelector('#c'), row)).toBe(3);
	});

	it('is null outside a row of the list', () => {
		expect(rowIdAt(list, list)).toBeNull();
		expect(rowIdAt(outside, list)).toBeNull();
		expect(rowIdAt(null, list)).toBeNull();
	});
});
