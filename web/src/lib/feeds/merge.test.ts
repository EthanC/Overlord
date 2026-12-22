import { describe, expect, it } from 'vitest';

import type { FeedItem } from '#lib/api/types.ts';
import { compareItems, mergeItems, newerOrEqual, sameJson, timestampMicros } from './merge';

const item = (id: number, published_at: string, payload: FeedItem['payload'] = {}): FeedItem => ({
	id,
	external_id: `e${id}`,
	published_at,
	payload
});

describe('timestampMicros', () => {
	it('keeps sub-millisecond precision', () => {
		expect(timestampMicros('2026-01-01T00:00:00.000002Z')).toBeGreaterThan(
			timestampMicros('2026-01-01T00:00:00.000001Z')
		);
		expect(
			timestampMicros('2026-01-01T00:00:01Z') - timestampMicros('2026-01-01T00:00:00.5Z')
		).toBe(500_000);
	});
});

describe('compareItems', () => {
	it('orders newest first, then by id', () => {
		const items = [
			item(1, '2026-01-01T00:00:00Z'),
			item(3, '2026-01-01T00:00:00.5Z'),
			item(2, '2026-01-01T00:00:00Z')
		];
		expect(items.toSorted(compareItems).map((i) => i.id)).toEqual([3, 2, 1]);
	});
});

describe('mergeItems', () => {
	it('adds new items, replaces updated ones and keeps order', () => {
		const current = [item(2, '2026-01-01T00:02:00Z'), item(1, '2026-01-01T00:01:00Z')];
		const merged = mergeItems(current, [
			item(3, '2026-01-01T00:03:00Z'),
			item(1, '2026-01-01T00:01:00Z', { edited: true })
		]);
		expect(merged.map((i) => i.id)).toEqual([3, 2, 1]);
		expect(merged[2]?.payload).toEqual({ edited: true });
	});

	it('returns the same array when nothing arrives', () => {
		const current = [item(1, '2026-01-01T00:01:00Z')];
		expect(mergeItems(current, [])).toBe(current);
	});

	it('keeps the object of an item that comes back unchanged', () => {
		const current = [
			item(2, '2026-01-01T00:02:00Z', { text: 'two', metrics: { likes: 2 } }),
			item(1, '2026-01-01T00:01:00Z', { text: 'one', media: [{ url: '/a.png' }] })
		];
		const merged = mergeItems(current, [
			item(3, '2026-01-01T00:03:00Z'),
			item(2, '2026-01-01T00:02:00Z', { text: 'two', metrics: { likes: 3 } }),
			item(1, '2026-01-01T00:01:00Z', { media: [{ url: '/a.png' }], text: 'one' })
		]);
		expect(merged.map((i) => i.id)).toEqual([3, 2, 1]);
		expect(merged[1]).not.toBe(current[0]);
		expect(merged[1]?.payload).toEqual({ text: 'two', metrics: { likes: 3 } });
		expect(merged[2]).toBe(current[1]);
	});

	it('returns the same array when everything comes back unchanged', () => {
		const current = [item(2, '2026-01-01T00:02:00Z', { n: 2 }), item(1, '2026-01-01T00:01:00Z')];
		const reloaded = [item(2, '2026-01-01T00:02:00Z', { n: 2 }), item(1, '2026-01-01T00:01:00Z')];
		expect(mergeItems(current, reloaded)).toBe(current);
	});

	it('replaces an item whose time changed', () => {
		const current = [item(1, '2026-01-01T00:01:00Z')];
		const merged = mergeItems(current, [item(1, '2026-01-01T00:05:00Z')]);
		expect(merged[0]?.published_at).toBe('2026-01-01T00:05:00Z');
	});
});

describe('sameJson', () => {
	it('compares values deeply', () => {
		expect(sameJson({ a: [1, { b: null }], c: 'x' }, { c: 'x', a: [1, { b: null }] })).toBe(true);
		expect(sameJson({ a: [1, 2] }, { a: [1, 3] })).toBe(false);
		expect(sameJson({ a: 1 }, { a: 1, b: 2 })).toBe(false);
		expect(sameJson({ a: 1, b: undefined as never }, { a: 1, c: 2 })).toBe(false);
		expect(sameJson([1], { 0: 1 })).toBe(false);
		expect(sameJson(null, {})).toBe(false);
		expect(sameJson('1', 1)).toBe(false);
	});
});

describe('newerOrEqual', () => {
	it('keeps the boundary and everything newer', () => {
		const items = [
			item(3, '2026-01-01T00:00:03Z'),
			item(2, '2026-01-01T00:00:02Z'),
			item(1, '2026-01-01T00:00:01Z')
		];
		expect(newerOrEqual(items, items[1]!).map((i) => i.id)).toEqual([3, 2]);
	});
});
