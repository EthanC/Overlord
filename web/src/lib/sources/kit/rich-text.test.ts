import { describe, expect, it } from 'vitest';

import type { FeedBlock } from '#lib/api/types.ts';
import {
	feedText,
	MAX_NESTING,
	payloadText,
	plainText,
	type ShownBlock,
	type ShownSpan
} from './rich-text';

/** One paragraph of `spans`. */
const para = (...spans: ShownSpan[]): ShownBlock[] => [{ type: 'paragraph', spans }];

/** Whom the spans of a text mention. */
const mentions = (...spans: { text: string; link?: string }[]) =>
	feedText(spans).flatMap((block) =>
		block.type === 'paragraph' ? block.spans.map((span) => span.mention) : []
	);

describe('feedText', () => {
	it('reads plain text as one paragraph, trimmed', () => {
		expect(feedText('  Hello\nworld ')).toEqual(para({ text: 'Hello\nworld' }));
		expect(feedText('   ')).toEqual([]);
		expect(feedText('')).toEqual([]);
	});

	it('keeps several marks on one span', () => {
		const all = {
			text: 'the docs',
			bold: true,
			italic: true,
			underline: true,
			strike: true,
			code: true,
			link: 'https://example.com/docs'
		} as const;
		expect(feedText([{ text: 'Read ' }, all])).toEqual(para({ text: 'Read ' }, all));
	});

	it('drops marks that are not true, unsafe links and spans without text', () => {
		expect(
			feedText([
				{ text: 'a', bold: false, italic: 'yes', code: 1 },
				{ text: '' },
				{ bold: true },
				'b',
				null,
				{ text: 'c', link: 'javascript:alert(1)' },
				{ text: 'd', link: ' http://example.com/d ' }
			])
		).toEqual(para({ text: 'ac' }, { text: 'd', link: 'http://example.com/d' }));
	});

	it('links email addresses, and nothing else by mailto', () => {
		const mail = { text: 'me@example.com', link: 'mailto:me@example.com' };
		expect(feedText([{ text: 'Write ' }, mail])).toEqual(para({ text: 'Write ' }, mail));
		for (const link of [
			'mailto:',
			'mailto:me',
			'mailto:me@example.com?bcc=you@example.com',
			'mailto:me@example.com,you@example.com'
		]) {
			expect(feedText([{ text: 'me', link }])).toEqual(para({ text: 'me' }));
		}
	});

	it('tells whom a linked @handle mentions', () => {
		expect(mentions({ text: '@NASA', link: 'https://x.com/nasa' })).toEqual(['NASA']);
		expect(mentions({ text: '@a.b-c', link: 'https://example.com/@a.b-c/' })).toEqual(['a.b-c']);
		// No link, no handle, a link to somebody or something else, and more than a handle.
		expect(
			mentions(
				{ text: '@nasa ' },
				{ text: '@', link: 'https://x.com/' },
				{ text: '@nasa', link: 'https://x.com/esa' },
				{ text: '@nasa', link: 'https://x.com/nasa/status/1' },
				{ text: 'nasa', link: 'https://x.com/nasa' },
				{ text: '#nasa', link: 'https://x.com/nasa' }
			)
		).not.toContainEqual(expect.any(String));
	});

	it('keeps whom a cut mention names', () => {
		const spans = [{ text: 'Hi ' }, { text: '@graceloop', link: 'https://x.com/graceloop' }];
		expect(feedText(spans, 8)).toEqual(
			para(
				{ text: 'Hi ' },
				{ text: '@gra', link: 'https://x.com/graceloop', mention: 'graceloop' },
				{ text: '…' }
			)
		);
	});

	it('joins adjacent spans of the same format', () => {
		expect(
			feedText([
				{ text: 'a', bold: true, italic: true },
				{ text: 'b', italic: true, bold: true },
				{ text: 'c', bold: true },
				{ text: 'd', bold: true, link: 'https://example.com/' },
				{ text: 'e', bold: true, link: 'https://example.com/' }
			])
		).toEqual(
			para(
				{ text: 'ab', bold: true, italic: true },
				{ text: 'c', bold: true },
				{ text: 'de', bold: true, link: 'https://example.com/' }
			)
		);
	});

	it('keeps the time a span states, when it is a date', () => {
		const time = '2026-12-13T12:30:53.366Z';
		expect(feedText([{ text: '16 hours ago', time }, { text: ' · News' }])).toEqual(
			para({ text: '16 hours ago', time }, { text: ' · News' })
		);
		// Anything else is no time, and the span joins its neighbours again.
		for (const bad of ['yesterday', '', '   ', 1797165053366, null, true, {}]) {
			expect(feedText([{ text: '16 hours ago', time: bad }, { text: ' · News' }])).toEqual(
				para({ text: '16 hours ago · News' })
			);
		}
		expect(feedText([{ text: 'Soon', time: ` ${time} ` }])).toEqual(para({ text: 'Soon', time }));
	});

	it('joins spans that state the same time only', () => {
		const time = '2026-12-13T12:30:53Z';
		expect(
			feedText([
				{ text: 'a', time },
				{ text: 'b', time },
				{ text: 'c', time: '2026-12-14T00:00:00Z' },
				{ text: 'd' },
				{ text: 'e', time, bold: true }
			])
		).toEqual(
			para(
				{ text: 'ab', time },
				{ text: 'c', time: '2026-12-14T00:00:00Z' },
				{ text: 'd' },
				{ text: 'e', time, bold: true }
			)
		);
	});

	it('cuts a span that states a time without putting the ellipsis in it', () => {
		const time = '2026-12-13T12:30:53Z';
		expect(feedText([{ text: '16 hours ago', time }, { text: ' · News' }], 9)).toEqual(
			para({ text: '16 hours', time }, { text: '…' })
		);
		expect(feedText([{ text: '16 hours ago', time }, { text: ' · News' }], 16)).toEqual(
			para({ text: '16 hours ago', time }, { text: ' · …' })
		);
	});

	it('trims across spans', () => {
		expect(
			feedText([{ text: '  ' }, { text: ' Hi ', bold: true }, { text: 'there ' }, { text: ' \n' }])
		).toEqual(para({ text: 'Hi ', bold: true }, { text: 'there' }));
		expect(
			feedText([
				{ text: ' ', bold: true },
				{ text: '\n', code: true }
			])
		).toEqual([]);
	});

	it('reads blocks', () => {
		expect(
			feedText([
				{ type: 'heading', level: 2, spans: [{ text: ' Setup ' }] },
				{ type: 'paragraph', spans: [{ text: 'Run ' }, { text: 'this', bold: true }] },
				{
					type: 'list',
					items: [
						[{ type: 'paragraph', spans: [{ text: 'one' }] }],
						[
							{ type: 'paragraph', spans: [{ text: 'two' }] },
							{
								type: 'list',
								ordered: true,
								start: 3,
								items: [[{ type: 'paragraph', spans: [{ text: 'a' }] }]]
							}
						]
					]
				},
				{ type: 'code', text: '\n\n  let x = 1;\n  x\n\n', language: ' rust ' }
			])
		).toEqual([
			{ type: 'heading', level: 2, spans: [{ text: 'Setup' }] },
			{ type: 'paragraph', spans: [{ text: 'Run ' }, { text: 'this', bold: true }] },
			{
				type: 'list',
				ordered: false,
				items: [
					para({ text: 'one' }),
					[
						{ type: 'paragraph', spans: [{ text: 'two' }] },
						{ type: 'list', ordered: true, start: 3, items: [para({ text: 'a' })] }
					]
				]
			},
			{ type: 'code', text: '  let x = 1;\n  x', language: 'rust' }
		]);
	});

	it('drops empty and unknown blocks and fixes bad values', () => {
		expect(
			feedText([
				{ type: 'paragraph', spans: [{ text: '  ' }] },
				{ type: 'heading', level: 9, spans: [{ text: 'Big' }] },
				{ type: 'heading', level: 'x', spans: [{ text: 'Odd' }] },
				{ type: 'heading', level: 0, spans: [] },
				{ type: 'list', items: [[], [{ type: 'paragraph', spans: [] }]] },
				{ type: 'list', items: 'nope' },
				{ type: 'list', start: 5, items: [[{ type: 'paragraph', spans: [{ text: 'x' }] }]] },
				{ type: 'list', ordered: true, start: -1, items: [[{ type: 'code', text: 'y' }]] },
				{ type: 'code', text: ' \n ', language: 'sh' },
				{ type: 'code', text: 'z', language: 'x'.repeat(40) },
				{ type: 'quote', spans: [{ text: 'q' }] },
				'stray',
				null
			])
		).toEqual([
			{ type: 'heading', level: 6, spans: [{ text: 'Big' }] },
			{ type: 'heading', level: 1, spans: [{ text: 'Odd' }] },
			{ type: 'list', ordered: false, items: [para({ text: 'x' })] },
			{ type: 'list', ordered: true, items: [[{ type: 'code', text: 'y' }]] },
			{ type: 'code', text: 'z' }
		]);
	});

	it('drops lists nested too deep', () => {
		let value: unknown = [{ type: 'paragraph', spans: [{ text: 'deep' }] }];
		for (let depth = 0; depth <= MAX_NESTING; depth++) value = [{ type: 'list', items: [value] }];
		expect(feedText(value as never)).toEqual([]);
		let ok: unknown = [{ type: 'paragraph', spans: [{ text: 'ok' }] }];
		for (let depth = 0; depth < MAX_NESTING; depth++) ok = [{ type: 'list', items: [ok] }];
		expect(plainText(feedText(ok as never))).toBe('ok');
	});

	it('reads block quotes, nested in lists and lists in them', () => {
		const quoted = { type: 'paragraph', spans: [{ text: 'quoted' }] };
		expect(
			feedText([
				{ type: 'blockquote', blocks: [quoted, { type: 'list', items: [[quoted]] }] },
				{ type: 'blockquote', blocks: [{ type: 'paragraph', spans: [] }] },
				{ type: 'blockquote' },
				{ type: 'list', items: [[{ type: 'blockquote', blocks: [quoted] }]] }
			])
		).toEqual([
			{
				type: 'blockquote',
				blocks: [
					{ type: 'paragraph', spans: [{ text: 'quoted' }] },
					{ type: 'list', ordered: false, items: [para({ text: 'quoted' })] }
				]
			},
			{
				type: 'list',
				ordered: false,
				items: [[{ type: 'blockquote', blocks: para({ text: 'quoted' }) }]]
			}
		]);
	});

	it('limits nesting of lists and block quotes together', () => {
		let value: unknown = [{ type: 'paragraph', spans: [{ text: 'deep' }] }];
		for (let depth = 0; depth < MAX_NESTING; depth++) {
			value =
				depth % 2 ? [{ type: 'list', items: [value] }] : [{ type: 'blockquote', blocks: value }];
		}
		expect(plainText(feedText(value as never))).toBe('deep');
		expect(feedText([{ type: 'blockquote', blocks: value }] as never)).toEqual([]);
	});

	it('cuts long text with an ellipsis', () => {
		expect(feedText('abcdef', 4)).toEqual(para({ text: 'abc…' }));
		expect(feedText('abcd', 4)).toEqual(para({ text: 'abcd' }));
		expect(feedText([{ text: 'ab' }, { text: 'cdef', bold: true }], 4)).toEqual(
			para({ text: 'ab' }, { text: 'c', bold: true }, { text: '…' })
		);
		expect(feedText([{ text: 'ab', italic: true }, { text: 'cd' }, { text: 'ef' }], 4)).toEqual(
			para({ text: 'ab', italic: true }, { text: 'c…' })
		);
		expect(feedText('😀😀😀😀😀', 3)).toEqual(para({ text: '😀😀…' }));
	});

	it('cuts long blocks with an ellipsis where they overrun', () => {
		const blocks: FeedBlock[] = [
			{ type: 'heading', level: 1, spans: [{ text: 'Head' }] },
			{
				type: 'list',
				items: [
					[{ type: 'paragraph', spans: [{ text: 'one' }] }],
					[{ type: 'paragraph', spans: [{ text: 'two' }] }]
				]
			},
			{ type: 'code', text: 'code' }
		];
		expect(feedText(blocks, 8)).toEqual([
			{ type: 'heading', level: 1, spans: [{ text: 'Head' }] },
			// The budget ran out with the first item: the second stands for the rest.
			{ type: 'list', ordered: false, items: [para({ text: 'one' }), para({ text: '…' })] }
		]);
		expect(feedText(blocks, 13)).toEqual([
			{ type: 'heading', level: 1, spans: [{ text: 'Head' }] },
			{ type: 'list', ordered: false, items: [para({ text: 'one' }), para({ text: 'two' })] },
			{ type: 'code', text: 'co…' }
		]);
		expect(feedText(blocks, 14)).toHaveLength(3);
		expect(
			feedText(
				[
					{
						type: 'blockquote',
						blocks: [
							{ type: 'paragraph', spans: [{ text: 'abc' }] },
							{ type: 'paragraph', spans: [{ text: 'def' }] }
						]
					},
					{ type: 'paragraph', spans: [{ text: 'after' }] }
				],
				5
			)
		).toEqual([
			{ type: 'blockquote', blocks: [...para({ text: 'abc' }), ...para({ text: 'd…' })] }
		]);
	});

	it('reads anything else as no text', () => {
		expect(feedText(undefined)).toEqual([]);
		expect(feedText(42)).toEqual([]);
		expect(feedText({ text: 'Hi' })).toEqual([]);
	});
});

/** The spans of a text that is one paragraph. */
const spans = (value: unknown, max?: number) => {
	const [block] = feedText(value as never, max);
	return block?.type === 'paragraph' ? block.spans : [];
};

describe('icons', () => {
	const icon = { url: 'https://example.com/a.png' };
	const tag = (more: object = {}) => ({ text: '#a', link: 'https://example.com/a', icon, ...more });

	it('are read with their end, and dropped when they are not safe to show', () => {
		const until = '2027-01-28T23:59:00Z';
		expect(spans([tag({ icon: { ...icon, until } })])[0]?.icon).toEqual({
			...icon,
			until: Date.parse(until)
		});
		expect(spans([tag()])[0]?.icon).toEqual(icon);
		const odd = [
			{ url: 'javascript:alert(1)' },
			{ url: ' ' },
			{ url: 7 },
			{ ...icon, until: 'soon' },
			{ ...icon, until: 7 },
			'x',
			null
		];
		for (const value of odd) expect(spans([tag({ icon: value })])[0]).not.toHaveProperty('icon');
	});

	it('are never joined with what follows', () => {
		expect(spans([tag(), tag()])).toHaveLength(2);
		expect(spans([{ text: 'a', icon }, { text: 'b' }])).toHaveLength(2);
	});

	it('go with the whole word when the text is cut', () => {
		const long = [tag({ text: '#hashtag' }), { text: ' and more' }];
		expect(spans(long, 5)).toEqual([
			{ text: '#has', link: 'https://example.com/a' },
			{ text: '…' }
		]);
		expect(spans(long, 9)[0]).toEqual({ ...tag({ text: '#hashtag' }) });
	});
});

describe('plainText', () => {
	it('puts blocks and items on lines of their own', () => {
		expect(
			plainText(
				feedText([
					{ type: 'paragraph', spans: [{ text: 'Hi ' }, { text: 'there', bold: true }] },
					{
						type: 'list',
						items: [
							[{ type: 'paragraph', spans: [{ text: 'a' }] }],
							[{ type: 'paragraph', spans: [{ text: 'b' }] }]
						]
					},
					{ type: 'blockquote', blocks: [{ type: 'paragraph', spans: [{ text: 'q' }] }] },
					{ type: 'code', text: 'x\ny' }
				])
			)
		).toBe('Hi there\na\nb\nq\nx\ny');
	});
});

describe('payloadText', () => {
	it('takes the first key with text', () => {
		const payload = { body: '  ', text: [{ text: 'Hi', italic: true }], content: 'Later' };
		expect(payloadText(payload, ['body', 'text', 'content'])).toEqual(
			para({ text: 'Hi', italic: true })
		);
		expect(payloadText(payload, ['missing'])).toEqual([]);
		expect(payloadText('Hi', ['body'])).toEqual([]);
	});
});
