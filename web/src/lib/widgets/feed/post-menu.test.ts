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

	it('has no text or link for a media-only post', () => {
		expect(postCopy(item({ media: [] }))).toEqual({ text: '' });
		expect(postCopy(item('not a record'))).toEqual({ text: '' });
	});
});

describe('rowIdAt', () => {
	const list = document.createElement('ol');
	list.innerHTML = '<li data-id="42"><p><a href="#">x</a></p></li>';
	const outside = document.createElement('li');
	outside.dataset.id = '7';

	it('finds the row holding the target', () => {
		expect(rowIdAt(list.querySelector('a'), list)).toBe(42);
	});

	it('is null outside a row of the list', () => {
		expect(rowIdAt(list, list)).toBeNull();
		expect(rowIdAt(outside, list)).toBeNull();
		expect(rowIdAt(null, list)).toBeNull();
	});
});
