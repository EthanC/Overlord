import { describe, expect, it } from 'vitest';

import { hueFor } from '#lib/sources/kit/post-context.ts';
import {
	itemLimit,
	limitPosition,
	listSettings,
	MAX_ACTIONS,
	MAX_LIMIT,
	MAX_TITLE,
	NO_LIMIT_POSITION,
	positionLimit,
	rowPicture,
	shownRow,
	shownRows
} from './list';

describe('listSettings', () => {
	it('reads a known limit, else every item, and drops anything else', () => {
		expect(listSettings({ limit: 20 })).toEqual({ limit: 20 });
		// Row style and size were settings once: stored ones are dropped.
		expect(listSettings({ variant: 'muted', size: 'sm', limit: 'ten' })).toEqual({ limit: null });
		expect(listSettings({})).toEqual({ limit: null });
	});
});

describe('itemLimit', () => {
	it('is a whole number from 1 to MAX_LIMIT, else none', () => {
		expect(itemLimit(5)).toBe(5);
		expect(itemLimit(2.4)).toBe(2);
		expect(itemLimit(MAX_LIMIT + 1)).toBe(MAX_LIMIT);
		for (const value of [0, -3, 0.4, Number.NaN, Number.POSITIVE_INFINITY, null, '5']) {
			expect(itemLimit(value)).toBeNull();
		}
	});
});

const src = (value: string) =>
	shownRow({ id: 'x', title: 'T', media: { type: 'image', src: value } })?.media;

describe('limit slider', () => {
	it('puts "every item" just past the largest limit', () => {
		expect(limitPosition(null)).toBe(NO_LIMIT_POSITION);
		expect(limitPosition(7)).toBe(7);
		expect(positionLimit(NO_LIMIT_POSITION)).toBeNull();
		expect(positionLimit(MAX_LIMIT)).toBe(MAX_LIMIT);
		expect(positionLimit(1)).toBe(1);
	});
});

describe('shownRow', () => {
	it('reads a full row', () => {
		expect(
			shownRow({
				id: 'x',
				media: { type: 'image', src: ' https://example.com/a.png ', alt: 'A cat' },
				title: ' Title ',
				description: 'Line one\n  line two',
				actions: [{ label: 'Open', url: 'https://example.com' }]
			})
		).toEqual({
			id: 'x',
			media: { type: 'image', src: 'https://example.com/a.png', alt: 'A cat' },
			title: 'Title',
			description: [{ text: 'Line one line two' }],
			actions: [{ label: 'Open', url: 'https://example.com' }]
		});
	});

	it('is no row without an id or anything to show', () => {
		expect(shownRow({ title: 'No id' })).toBeUndefined();
		expect(shownRow({ id: '', title: 'Empty id' })).toBeUndefined();
		for (const value of [undefined, null, 'text', 3, [], {}, { id: 'x', title: '  ' }]) {
			expect(shownRow(value)).toBeUndefined();
		}
		expect(
			shownRow({ id: 'x', media: { type: 'image', src: 'javascript:alert(1)' } })
		).toBeUndefined();
	});

	it('accepts image data URLs and server paths, not other schemes', () => {
		expect(src('data:image/svg+xml;base64,AA')).toMatchObject({ type: 'image' });
		expect(src('/demo/poster.webp')).toMatchObject({ type: 'image' });
		expect(src('//evil.example/a.png')).toBeUndefined();
		expect(src('data:text/html,hi')).toBeUndefined();
		expect(
			shownRow({ id: 'x', title: 'T', media: { type: 'video', src: 'https://e.com' } })?.media
		).toBe(undefined);
	});

	it('gives an avatar initials from its name, else the title, and needs one without a picture', () => {
		expect(
			shownRow({ id: 'x', media: { type: 'avatar', name: 'Ada Byte', hue: 400 } })?.media
		).toEqual({
			type: 'avatar',
			name: 'Ada Byte',
			hue: 40
		});
		expect(
			shownRow({ id: 'x', title: 'Grace', media: { type: 'avatar', name: ' ' } })?.media
		).toEqual({
			type: 'avatar',
			name: 'Grace',
			hue: hueFor('Grace')
		});
		expect(
			shownRow({ id: 'x', media: { type: 'avatar', name: '', src: 'https://example.com/p.png' } })
				?.media
		).toMatchObject({ src: 'https://example.com/p.png', name: '' });
		expect(shownRow({ id: 'x', media: { type: 'avatar', name: '🚀' } })).toBeUndefined();
	});

	it('links the title to an http(s) url, and only a title', () => {
		expect(shownRow({ id: 'x', title: 'Go', url: ' https://example.com/go ' })).toEqual({
			id: 'x',
			title: 'Go',
			url: 'https://example.com/go',
			actions: []
		});
		expect(shownRow({ id: 'x', title: 'Go', url: 'javascript:alert(1)' })?.url).toBeUndefined();
		expect(shownRow({ id: 'x', description: 'No title', url: 'https://example.com' })).toEqual({
			id: 'x',
			description: [{ text: 'No title' }],
			actions: []
		});
		expect(shownRow({ id: 'x', url: 'https://example.com' })).toBeUndefined();
	});

	it('reads a formatted description as one line, keeping http(s) links', () => {
		expect(
			shownRow({
				id: 'x',
				description: [
					{ text: ' Sports ·\n Trending with ' },
					{ text: 'Bills', link: 'https://x.com/search?q=Bills' },
					{ text: ', ' },
					{ text: 'Bad', link: 'javascript:alert(1)' }
				]
			})?.description
		).toEqual([
			{ text: 'Sports · Trending with ' },
			{ text: 'Bills', link: 'https://x.com/search?q=Bills' },
			{ text: ', Bad' }
		]);
		// An age keeps the time it states, a link beside it or not.
		const time = '2026-12-13T12:30:53.366Z';
		expect(
			shownRow({
				id: 'x',
				description: [
					{ text: ' 16 hours\n ago', time },
					{ text: ' · News · ' },
					{ text: '78K posts', link: 'https://x.com/i/trending/1' }
				]
			})?.description
		).toEqual([
			{ text: '16 hours ago', time },
			{ text: ' · News · ' },
			{ text: '78K posts', link: 'https://x.com/i/trending/1' }
		]);
		expect(
			shownRow({ id: 'x', description: [{ text: '16 hours ago', time: 'then' }] })?.description
		).toEqual([{ text: '16 hours ago' }]);
		// Blocks show as their text, on one line.
		expect(
			shownRow({
				id: 'x',
				description: [
					{ type: 'paragraph', spans: [{ text: 'One' }] },
					{ type: 'paragraph', spans: [{ text: 'two' }] }
				]
			})?.description
		).toEqual([{ text: 'One two' }]);
		expect(shownRow({ id: 'x', title: 'T', description: '  \n ' })?.description).toBeUndefined();
	});

	it('keeps actions with a label and an http(s) link, up to the limit', () => {
		const actions = [
			{ label: 'No link' },
			{ label: 'Bad', url: 'ftp://example.com' },
			{ url: 'https://example.com/no-label' },
			...Array.from({ length: MAX_ACTIONS + 2 }, (_, n) => ({
				label: `Go ${n}`,
				url: `https://example.com/${n}`
			}))
		];
		expect(shownRow({ id: 'x', actions })?.actions.map((action) => action.label)).toEqual([
			'Go 0',
			'Go 1',
			'Go 2'
		]);
	});

	it('cuts a long title', () => {
		const title = shownRow({ id: 'x', title: 'x'.repeat(MAX_TITLE + 10) })?.title ?? '';
		expect(Array.from(title)).toHaveLength(MAX_TITLE);
		expect(title.endsWith('…')).toBe(true);
	});
});

/** The viewer's picture of the row an item makes. */
const pictureOf = (item: Record<string, unknown>) => {
	const shown = shownRow({ id: 'x', ...item });
	return shown ? rowPicture(shown) : undefined;
};

describe('title icons', () => {
	const icon = { url: 'https://example.com/a.png' };

	it('go with a title, when they are safe to show', () => {
		expect(shownRow({ id: 'a', title: '#a', title_icon: icon })?.titleIcon).toEqual(icon);
		const none = [
			{ id: 'a', title: '#a', title_icon: { url: 'javascript:alert(1)' } },
			{ id: 'a', description: 'a', title_icon: icon }
		];
		for (const item of none) expect(shownRow(item)).not.toHaveProperty('titleIcon');
	});
});

describe('rowPicture', () => {
	const image = { type: 'image', src: 'https://example.com/a.png' };

	it('is the picture as the viewer shows it, described by its own description', () => {
		expect(pictureOf({ title: 'Title', media: { ...image, alt: 'A cat' } })).toEqual({
			type: 'image',
			url: 'https://example.com/a.png',
			alt: 'A cat'
		});
	});

	it('is described by the row title without a description, else by nothing', () => {
		expect(pictureOf({ title: 'Title', media: image })).toEqual({
			type: 'image',
			url: 'https://example.com/a.png',
			alt: 'Title'
		});
		expect(pictureOf({ title: 'Title', media: { ...image, alt: '  ' } })?.alt).toBe('Title');
		expect(pictureOf({ media: image })).toEqual({
			type: 'image',
			url: 'https://example.com/a.png'
		});
	});

	it('is none for a row with an avatar or without media', () => {
		expect(
			pictureOf({ media: { type: 'avatar', name: 'Ada Byte', src: 'https://example.com/p.png' } })
		).toBeUndefined();
		expect(pictureOf({ title: 'Title' })).toBeUndefined();
	});
});

describe('shownRows', () => {
	it('keeps the order, skips rows with nothing to show and repeated ids, and stops at the limit', () => {
		const items = [
			{ id: 'a', title: 'A' },
			{ id: 'b' },
			{ id: 'a', title: 'Again' },
			'junk',
			{ id: 'c', title: 'C' },
			{ id: 'd', title: 'D' }
		];
		expect(shownRows(items, null).map((row) => row.id)).toEqual(['a', 'c', 'd']);
		expect(shownRows(items, 2).map((row) => row.id)).toEqual(['a', 'c']);
		expect(shownRows([], 5)).toEqual([]);
	});
});
