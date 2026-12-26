import { describe, expect, it } from 'vitest';

import type { FeedPost, JsonValue } from '#lib/api/types.ts';
import { feedPost, isBare, MAX_POST_URL, postPath } from './parent-post';
import { MAX_QUOTE_TEXT } from './quote';
import { plainText } from './rich-text';

const URL = 'https://x.com/ada_byte/status/7';
const POST = {
	author: { name: 'Ada Byte', handle: 'ada_byte', avatar_hue: 1 },
	published_at: '2026-12-01T12:00:00Z',
	body: 'どちら?',
	translation: { text: 'Which one?', source_language: 'ja' },
	media: [{ type: 'image', url: 'https://example.com/a.png' }],
	poll: { options: [{ label: 'A', votes: 1 }] },
	url: URL
} as unknown as FeedPost;

describe('postPath', () => {
	it('asks for a post by its link', () => {
		expect(postPath('x', URL)).toBe('/posts/x?url=https%3A%2F%2Fx.com%2Fada_byte%2Fstatus%2F7');
		expect(postPath('x', URL, true)).toBe(
			'/posts/x?url=https%3A%2F%2Fx.com%2Fada_byte%2Fstatus%2F7&translate=true'
		);
		expect(postPath('demo', 'https://example.com/a?b=1&c=ü#d')).toBe(
			'/posts/demo?url=https%3A%2F%2Fexample.com%2Fa%3Fb%3D1%26c%3D%C3%BC%23d'
		);
	});

	it('is none without a resolver or a link, or for a link too long to ask by', () => {
		for (const resolver of [undefined, '', '../x', 'X']) {
			expect(postPath(resolver, URL)).toBeUndefined();
		}
		expect(postPath('x', undefined)).toBeUndefined();
		expect(postPath('x', '')).toBeUndefined();
		expect(postPath('x', 'a'.repeat(MAX_POST_URL))).toBeDefined();
		expect(postPath('x', 'a'.repeat(MAX_POST_URL + 1))).toBeUndefined();
		expect(postPath('x', 'ü'.repeat(MAX_POST_URL / 2 + 1))).toBeUndefined();
	});
});

describe('feedPost', () => {
	it('reads what a post tells', () => {
		const post = feedPost(POST)!;
		expect(post).toMatchObject({
			author: { name: 'Ada Byte', handle: 'ada_byte' },
			publishedAt: '2026-12-01T12:00:00Z',
			translation: { code: 'ja' },
			media: [{ url: 'https://example.com/a.png' }],
			url: URL
		});
		expect(plainText(post.body)).toBe('どちら?');
		expect(post.poll?.options).toHaveLength(1);
		expect(isBare(post)).toBe(false);
	});

	it('leaves out what is missing, unsafe or malformed', () => {
		const bare = feedPost({
			author: { name: 'Ada Byte' },
			published_at: 'long ago',
			body: ' ',
			translation: { text: 'Of nothing.' },
			media: [{ type: 'image', url: 'javascript:alert(1)' }],
			poll: { options: [] },
			url: 'javascript:alert(1)'
		})!;
		expect(bare).toEqual({
			author: { name: 'Ada Byte', hue: expect.any(Number) },
			body: [],
			media: []
		});
		expect(isBare(bare)).toBe(true);
		for (const value of [undefined, null, 'ada', [], {}, { author: {} }] as JsonValue[]) {
			expect(feedPost(value)).toBeUndefined();
		}
	});

	it('cuts a long text and its translation short', () => {
		const long = 'a'.repeat(MAX_QUOTE_TEXT * 2);
		const post = feedPost({ ...POST, body: long, translation: { text: long } } as FeedPost)!;
		expect(plainText(post.body)).toHaveLength(MAX_QUOTE_TEXT);
		expect(plainText(post.translation!.text)).toHaveLength(MAX_QUOTE_TEXT);
	});
});
