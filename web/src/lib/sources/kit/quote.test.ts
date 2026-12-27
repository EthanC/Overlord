import { describe, expect, it } from 'vitest';

import { hueFor } from './post-context';
import {
	feedQuote,
	MAX_QUOTE_TEXT,
	MAX_QUOTE_TITLE,
	payloadQuote,
	quoteNouns,
	sameUser,
	type ShownQuotedPost
} from './quote';
import { plainText } from './rich-text';

/** What shows for `quote` inside a quoted post that can be shown. */
/** A quote with a title and the `kind` given, as read. */
const titled = (kind: unknown) =>
	feedQuote({ author: { name: 'Ada' }, title: 'Talk', kind } as never) as ShownQuotedPost;

const inside = (quote: unknown) =>
	(feedQuote({ author: { name: 'Ada' }, text: 'First', quote } as never) as ShownQuotedPost).quote;

describe('feedQuote', () => {
	it('reads a full quote', () => {
		expect(
			feedQuote({
				author: { name: 'Ada Byte', handle: 'adabyte', avatar_hue: 40 },
				published_at: '2026-12-01T10:00:00Z',
				text: ' Hello\nworld ',
				media: [{ type: 'image', url: 'https://example.com/a.png' }],
				url: 'https://example.com/posts/1'
			})
		).toEqual({
			kind: 'post',
			author: { name: 'Ada Byte', handle: 'adabyte', hue: 40 },
			publishedAt: '2026-12-01T10:00:00Z',
			text: [{ type: 'paragraph', spans: [{ text: 'Hello\nworld' }] }],
			media: [{ type: 'image', url: 'https://example.com/a.png' }],
			url: 'https://example.com/posts/1'
		});
	});

	it('reads the title of a long-form post', () => {
		expect(
			feedQuote({
				author: { name: 'Ada' },
				title: '  Six months\nwith a   keyboard ',
				text: 'Pros'
			})
		).toEqual({
			kind: 'post',
			author: { name: 'Ada', hue: hueFor('Ada') },
			title: 'Six months with a keyboard',
			text: [{ type: 'paragraph', spans: [{ text: 'Pros' }] }],
			media: []
		});
		// A title alone is enough to show.
		expect((feedQuote({ author: { name: 'Ada' }, title: 'Notes' }) as ShownQuotedPost).title).toBe(
			'Notes'
		);
		const long = (feedQuote({ author: { name: 'Ada' }, title: 'x'.repeat(300) }) as ShownQuotedPost)
			.title!;
		expect(Array.from(long)).toHaveLength(MAX_QUOTE_TITLE);
		expect(long.endsWith('…')).toBe(true);
		// An empty or non-string title is none.
		expect(feedQuote({ author: { name: 'Ada' }, title: ' ', text: 'Hi' })).not.toHaveProperty(
			'title'
		);
		expect(feedQuote({ author: { name: 'Ada' }, title: 5, text: 'Hi' })).not.toHaveProperty(
			'title'
		);
		expect(feedQuote({ author: { name: 'Ada' }, title: ' ' })).toEqual({
			kind: 'unavailable',
			reason: 'unknown'
		});
	});

	it('reads what a quote is when it is no post', () => {
		const broadcast = feedQuote({
			author: { name: 'Ada' },
			kind: 'broadcast',
			title: 'Launch day',
			media: [{ type: 'video', url: '/api/v1/media/x/28_1', stream: true, live: true, views: 7 }],
			url: 'https://x.com/i/broadcasts/1'
		}) as ShownQuotedPost;
		expect(broadcast.form).toBe('broadcast');
		expect(broadcast.media).toEqual([
			{ type: 'video', url: '/api/v1/media/x/28_1', stream: true, live: true, views: 7 }
		]);
		expect(quoteNouns(broadcast)).toEqual({ name: 'Broadcast', open: 'Open broadcast' });

		expect(titled('space').form).toBe('space');
		expect(quoteNouns(titled('space'))).toEqual({ name: 'Space', open: 'Open Space' });
		// A kind nobody knows is none: the quote is what its title makes it.
		for (const kind of ['webinar', 'Broadcast', 7, null, undefined]) {
			expect(titled(kind)).not.toHaveProperty('form');
		}
		expect(quoteNouns(titled(undefined))).toEqual({ name: 'Article', open: 'Open article' });
		expect(quoteNouns({})).toEqual({ name: 'Quoted post', open: 'Open quoted post' });
		// The post a quoted post quotes may be one too.
		expect(
			(inside({ author: { name: 'Bo' }, kind: 'space', title: 'Talk' }) as ShownQuotedPost).form
		).toBe('space');
	});

	it('keeps formatted text', () => {
		expect(
			(
				feedQuote({
					author: { name: 'Ada' },
					text: [{ text: 'Hi ' }, { text: 'there', bold: true, italic: true }]
				}) as ShownQuotedPost
			).text
		).toEqual([
			{ type: 'paragraph', spans: [{ text: 'Hi ' }, { text: 'there', bold: true, italic: true }] }
		]);
		expect(feedQuote({ author: { name: 'Ada' }, text: [{ text: ' ', bold: true }] })).toEqual({
			kind: 'unavailable',
			reason: 'unknown'
		});
	});

	it("reads the translation of a quoted post's text, and of the post inside it", () => {
		const quote = feedQuote({
			author: { name: 'Ada' },
			text: 'こんにちは',
			translation: { text: 'Hello', source_language: 'ja' },
			quote: {
				author: { name: 'Bo' },
				text: 'Hallo',
				translation: { text: 'Hello', source_language: 'de' }
			}
		}) as ShownQuotedPost;
		expect(quote.translation).toEqual({
			text: [{ type: 'paragraph', spans: [{ text: 'Hello' }] }],
			code: 'ja',
			language: 'Japanese'
		});
		expect((quote.quote as ShownQuotedPost).translation?.language).toBe('German');

		// None without a text to stand in for, and none that says nothing.
		const media = [{ type: 'image', url: 'https://example.com/a.png' }];
		const mediaOnly = feedQuote({
			author: { name: 'Ada' },
			media,
			translation: { text: 'Hello' }
		} as never) as ShownQuotedPost;
		expect(mediaOnly.kind).toBe('post');
		expect(mediaOnly.translation).toBeUndefined();
		const empty = feedQuote({
			author: { name: 'Ada' },
			text: 'Hallo',
			translation: { text: ' ' }
		}) as ShownQuotedPost;
		expect('translation' in empty).toBe(false);

		// Cut like the text.
		const long = feedQuote({
			author: { name: 'Ada' },
			text: 'Hallo',
			translation: { text: 'word '.repeat(400) }
		}) as ShownQuotedPost;
		expect(plainText(long.translation!.text).length).toBeLessThanOrEqual(MAX_QUOTE_TEXT);
	});

	it('is unavailable without an author or without text or media', () => {
		const unavailable = { kind: 'unavailable', reason: 'unknown' };
		expect(feedQuote({ author: { name: 'Ada' } })).toEqual(unavailable);
		expect(feedQuote({ author: { name: 'Ada' }, text: '  ' })).toEqual(unavailable);
		expect(
			feedQuote({ author: { name: 'Ada' }, media: [{ type: 'image', url: 'javascript:x' }] })
		).toEqual(unavailable);
		expect(feedQuote({ author: {}, text: 'Hi' })).toEqual(unavailable);
		expect(feedQuote({ text: 'Hi', url: 'https://example.com/p/1' })).toEqual({
			...unavailable,
			url: 'https://example.com/p/1'
		});
		expect(feedQuote({})).toEqual(unavailable);
	});

	it('is no quote when it is not an object', () => {
		expect(feedQuote(undefined)).toBeUndefined();
		expect(feedQuote(null)).toBeUndefined();
		expect(feedQuote('Hi')).toBeUndefined();
		expect(feedQuote(['Hi'])).toBeUndefined();
	});

	it('reads an unavailable quote and its reason', () => {
		expect(feedQuote({ unavailable: 'deleted', url: ' https://example.com/p/1 ' })).toEqual({
			kind: 'unavailable',
			reason: 'deleted',
			url: 'https://example.com/p/1'
		});
		for (const reason of ['private', 'blocked', 'unknown'] as const) {
			expect(feedQuote({ unavailable: reason })).toEqual({ kind: 'unavailable', reason });
		}
		expect(feedQuote({ unavailable: 'eaten', url: 'javascript:x' })).toEqual({
			kind: 'unavailable',
			reason: 'unknown'
		});
		// The mark wins over a post that could be shown.
		expect(feedQuote({ unavailable: 'private', author: { name: 'Ada' }, text: 'Hi' })).toEqual({
			kind: 'unavailable',
			reason: 'private'
		});
	});

	it('shows a quote with only media', () => {
		expect(
			feedQuote({ author: { handle: '@ada' }, media: [{ url: 'https://example.com/a.png' }] })
		).toEqual({
			kind: 'post',
			author: { name: 'ada', nameless: true, handle: 'ada', hue: hueFor('ada') },
			media: [{ type: 'image', url: 'https://example.com/a.png' }]
		});
	});

	it('reads the post a quoted post quotes, and nothing inside that one', () => {
		const quote = feedQuote({
			author: { name: 'Ada' },
			text: 'First',
			quote: {
				author: { name: 'Bo', handle: 'bo' },
				published_at: '2026-12-01T10:00:00Z',
				text: 'Second',
				url: 'https://example.com/posts/2',
				quote: { author: { name: 'Cy' }, text: 'Third' }
			}
		}) as ShownQuotedPost;
		expect(quote.quote).toEqual({
			kind: 'post',
			author: { name: 'Bo', handle: 'bo', hue: hueFor('bo') },
			publishedAt: '2026-12-01T10:00:00Z',
			text: [{ type: 'paragraph', spans: [{ text: 'Second' }] }],
			media: [],
			url: 'https://example.com/posts/2'
		});
	});

	it('reads a quoted post inside a quote that cannot be shown, and none from what is no object', () => {
		expect(inside({ unavailable: 'deleted', url: 'https://example.com/posts/2' })).toEqual({
			kind: 'unavailable',
			reason: 'deleted',
			url: 'https://example.com/posts/2'
		});
		// Nothing of it can be shown.
		expect(inside({ author: { name: 'Bo' } })).toEqual({ kind: 'unavailable', reason: 'unknown' });
		expect(inside(undefined)).toBeUndefined();
		expect(inside(null)).toBeUndefined();
		expect(inside('Second')).toBeUndefined();
		// A quote that cannot be shown itself shows none either.
		expect(
			feedQuote({ unavailable: 'private', quote: { author: { name: 'Bo' }, text: 'Second' } })
		).toEqual({ kind: 'unavailable', reason: 'private' });
		// The post inside is not enough to show the one around it.
		expect(
			feedQuote({ author: { name: 'Ada' }, quote: { author: { name: 'Bo' }, text: 'Second' } })
		).toEqual({ kind: 'unavailable', reason: 'unknown' });
	});

	it('drops a bad date and an unsafe link, and cuts long text', () => {
		const quote = feedQuote({
			author: { name: 'Ada' },
			published_at: 'yesterday',
			text: 'x'.repeat(MAX_QUOTE_TEXT + 10),
			url: 'javascript:alert(1)'
		}) as ShownQuotedPost;
		expect(quote.kind).toBe('post');
		expect(quote.publishedAt).toBeUndefined();
		expect(quote.url).toBeUndefined();
		expect(Array.from(plainText(quote.text!))).toHaveLength(MAX_QUOTE_TEXT);
		expect(plainText(quote.text!).endsWith('…')).toBe(true);
	});
});

describe('payloadQuote', () => {
	it('reads the quote field', () => {
		expect(payloadQuote({ quote: { author: { name: 'Ada' }, text: 'Hi' } })).toMatchObject({
			kind: 'post',
			text: [{ type: 'paragraph', spans: [{ text: 'Hi' }] }]
		});
		expect(payloadQuote({ quote: { unavailable: 'deleted' } })).toEqual({
			kind: 'unavailable',
			reason: 'deleted'
		});
		expect(payloadQuote({ body: 'Hi' })).toBeUndefined();
		expect(payloadQuote(null)).toBeUndefined();
	});
});

/** A shown user for `sameUser`. */
const user = (name: string, handle?: string, url?: string) => ({
	name,
	hue: 0,
	...(handle ? { handle } : {}),
	...(url ? { url } : {})
});

describe('sameUser', () => {
	it('matches by handle, in any case', () => {
		expect(sameUser(user('Ada', 'AdaByte'), user('Someone', 'adabyte'))).toBe(true);
		expect(sameUser(user('Ada', 'ada'), user('Ada', 'grace'))).toBe(false);
	});

	it('matches by profile link without both handles', () => {
		expect(
			sameUser(user('Ada', 'ada', 'https://x.com/ada'), user('Ada', undefined, 'https://x.com/ada'))
		).toBe(true);
		expect(
			sameUser(
				user('Ada', undefined, 'https://a.example'),
				user('Ada', undefined, 'https://b.example')
			)
		).toBe(false);
	});

	it('never matches by name alone, or without a user', () => {
		expect(sameUser(user('Ada'), user('Ada'))).toBe(false);
		expect(sameUser(user('Ada', 'ada'), undefined)).toBe(false);
	});
});
