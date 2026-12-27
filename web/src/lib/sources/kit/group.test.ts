import { describe, expect, it } from 'vitest';

import type { FeedItem } from '#lib/api/types.ts';
import { groupOrder } from './group';

/** An item of the group its letter names, such as `a`; newest first as they are listed. */
const items = (letters: string): FeedItem[] =>
	[...letters].map((payload, index) => ({
		id: index + 1,
		external_id: String(index + 1),
		published_at: '2026-12-01T12:00:00Z',
		payload
	}));
const sameLetter = (newer: FeedItem, older: FeedItem) => newer.payload === older.payload;

describe('groupOrder', () => {
	it('finds the runs of items that belong together, and keeps their order', () => {
		const given = items('abbbcdd');
		const order = groupOrder(given, sameLetter);
		expect(order.items).toBe(given);
		expect(Object.fromEntries(order.places)).toEqual({
			2: 'start',
			3: 'middle',
			4: 'end',
			6: 'start',
			7: 'end'
		});
		expect(Object.fromEntries(order.counts!)).toEqual({ 2: 3, 6: 2 });
	});

	it('takes only neighbours', () => {
		const order = groupOrder(items('aba'), sameLetter);
		expect(order.places.size).toBe(0);
		expect(order.counts).toBeUndefined();
	});

	it('takes a feed without items', () => {
		expect(groupOrder([], sameLetter).items).toEqual([]);
	});
});
