import { describe, expect, it } from 'vitest';

import type { FeedItem, JsonValue } from '#lib/api/types.ts';
import { continues, continuesThread, threadGoesOn, threadOrder } from './thread';

const ADA = { name: 'Ada Byte', handle: 'adabyte', url: 'https://example.com/@adabyte' };
const GRACE = { name: 'Grace Loop', handle: 'graceloop', url: 'https://example.com/@graceloop' };

const page = (id: number) => `https://example.com/posts/${id}`;

/**
 * Post `id`, written at minute `id`: by `author`, and a reply to post `parent` (by `to`) when
 * there is one.
 */
function post(
	id: number,
	author: Record<string, JsonValue> = ADA,
	parent?: number,
	more: Record<string, JsonValue> = {},
	to: Record<string, JsonValue> = author
): FeedItem {
	return {
		id,
		external_id: String(id),
		published_at: `2026-12-01T12:${String(id).padStart(2, '0')}:00Z`,
		payload: {
			author,
			url: page(id),
			...(parent === undefined ? {} : { reply: { to: [to], url: page(parent) } }),
			...more
		}
	};
}

/** Post 1 with `payload` in its payload's place. */
const odd = (payload: JsonValue): FeedItem => ({ ...post(1), payload });
const ids = (items: readonly FeedItem[]) => items.map((item) => item.id);
const places = (order: ReturnType<typeof threadOrder>) => Object.fromEntries(order.places);

describe('continues', () => {
	it('takes a reply to the post before it by the same author', () => {
		expect(continues(post(2, ADA, 1), post(1))).toBe(true);
	});

	it('takes the author by handle in any case, with or without its @', () => {
		const shouting = { name: 'ADA', handle: ' @AdaByte ' };
		expect(continues(post(2, shouting, 1), post(1))).toBe(true);
	});

	it('takes the author by profile where a handle is missing, and never by name', () => {
		const profile = { name: 'Ada', url: 'https://example.com/@adabyte' };
		expect(continues(post(2, profile, 1), post(1, profile))).toBe(true);
		expect(continues(post(2, profile, 1), post(1))).toBe(true);
		expect(continues(post(2, { name: 'Ada Byte' }, 1), post(1, { name: 'Ada Byte' }))).toBe(false);
	});

	it("refuses another author's reply", () => {
		expect(continues(post(2, GRACE, 1, {}, ADA), post(1))).toBe(false);
	});

	it('refuses a post that is no reply, and a reply to another post', () => {
		expect(continues(post(2), post(1))).toBe(false);
		expect(continues(post(3, ADA, 1), post(2))).toBe(false);
	});

	it('refuses a reply whose parent, or a parent whose page, is no http(s) link', () => {
		const parent = post(1, ADA, undefined, { url: 'javascript:alert(1)' });
		const reply = post(2, ADA, undefined, { reply: { to: [ADA], url: 'javascript:alert(1)' } });
		expect(continues(reply, parent)).toBe(false);
		expect(continues(post(2, ADA, 1), post(1, ADA, undefined, { url: null }))).toBe(false);
	});

	it('refuses a repost on either side', () => {
		const repost = { repost: { by: [GRACE] } };
		expect(continues(post(2, ADA, 1, repost), post(1))).toBe(false);
		expect(continues(post(2, ADA, 1), post(1, ADA, undefined, repost))).toBe(false);
	});

	it('reads any payload', () => {
		for (const payload of [null, 'text', 7, [], { author: 'ada', reply: 'x', url: 3 }]) {
			expect(continues(odd(payload), post(1))).toBe(false);
			expect(continues(post(2, ADA, 1), odd(payload))).toBe(false);
		}
	});
});

describe('threadOrder', () => {
	it('gives back a feed without a thread as it is', () => {
		const items = [post(3, GRACE), post(2), post(1)];
		const order = threadOrder(items);
		expect(order.items).toBe(items);
		expect(order.places.size).toBe(0);
		expect(threadOrder([]).items).toEqual([]);
	});

	it('turns a thread around, so that it reads from its first post', () => {
		// Newest first: a post, a thread of three, a post.
		const items = [post(5, GRACE), post(4, ADA, 3), post(3, ADA, 2), post(2), post(1, GRACE)];
		const order = threadOrder(items);
		expect(ids(order.items)).toEqual([5, 2, 3, 4, 1]);
		expect(places(order)).toEqual({ 2: 'start', 3: 'middle', 4: 'end' });
	});

	it('keeps the item objects', () => {
		const items = [post(3, ADA, 2), post(2, ADA, 1), post(1)];
		const order = threadOrder(items);
		expect(order.items).toEqual([items[2], items[1], items[0]]);
		for (const item of order.items) expect(items).toContain(item);
	});

	it("ends a thread at another author's post", () => {
		// Ada's reply to her post 1 came after Grace's post: it is a post of its own.
		const order = threadOrder([post(3, ADA, 1), post(2, GRACE), post(1)]);
		expect(ids(order.items)).toEqual([3, 2, 1]);
		expect(order.places.size).toBe(0);
	});

	it("ends a thread at the author's own post that is no reply", () => {
		const order = threadOrder([post(4, ADA, 2), post(3), post(2, ADA, 1), post(1)]);
		expect(ids(order.items)).toEqual([4, 3, 1, 2]);
		expect(places(order)).toEqual({ 1: 'start', 2: 'end' });
	});

	it('ends a thread at a reply to an earlier post of it', () => {
		// 3 answers 1, not 2: the thread is 1 and 2.
		const order = threadOrder([post(3, ADA, 1), post(2, ADA, 1), post(1)]);
		expect(ids(order.items)).toEqual([3, 1, 2]);
		expect(places(order)).toEqual({ 1: 'start', 2: 'end' });
	});

	it('starts a thread at a reply to a post that is not before it', () => {
		// Post 2 answers Grace's post 1; Ada's replies to it follow.
		const order = threadOrder([post(4, ADA, 3), post(3, ADA, 2), post(2, ADA, 1, {}, GRACE)]);
		expect(ids(order.items)).toEqual([2, 3, 4]);
		expect(places(order)).toEqual({ 2: 'start', 3: 'middle', 4: 'end' });
	});

	it('leaves a repost out of a thread', () => {
		const reposted = post(2, ADA, 1, { repost: { by: [GRACE] } });
		const order = threadOrder([post(3, ADA, 2), reposted, post(1)]);
		expect(ids(order.items)).toEqual([3, 2, 1]);
		expect(order.places.size).toBe(0);
	});

	it('finds every thread of a feed', () => {
		const items = [
			post(7, GRACE, 6),
			post(6, GRACE),
			post(5),
			post(4, ADA, 3),
			post(3, ADA, 2),
			post(2)
		];
		const order = threadOrder(items);
		expect(ids(order.items)).toEqual([6, 7, 5, 2, 3, 4]);
		expect(places(order)).toEqual({ 6: 'start', 7: 'end', 2: 'start', 3: 'middle', 4: 'end' });
	});

	it('takes in the older posts of a thread when their page is loaded', () => {
		// The first page ends in the middle of a thread: its loaded part shows by itself.
		const first = [post(4, GRACE), post(3, ADA, 2), post(2, ADA, 1)];
		const loaded = threadOrder(first);
		expect(ids(loaded.items)).toEqual([4, 2, 3]);
		expect(places(loaded)).toEqual({ 2: 'start', 3: 'end' });

		const whole = threadOrder([...first, post(1), post(0, GRACE)]);
		expect(ids(whole.items)).toEqual([4, 1, 2, 3, 0]);
		expect(places(whole)).toEqual({ 1: 'start', 2: 'middle', 3: 'end' });
	});

	it('puts a reply that arrives at the foot of the thread it continues', () => {
		const held = [post(2, ADA, 1), post(1), post(0, GRACE)];
		const order = threadOrder([post(3, ADA, 2), ...held]);
		expect(ids(order.items)).toEqual([1, 2, 3, 0]);
		expect(places(order)).toEqual({ 1: 'start', 2: 'middle', 3: 'end' });
	});
});

describe('places', () => {
	it('tell which posts follow another and which are followed', () => {
		expect(
			['start', 'middle', 'end', undefined].map((place) => continuesThread(place as never))
		).toEqual([false, true, true, false]);
		expect(
			['start', 'middle', 'end', undefined].map((place) => threadGoesOn(place as never))
		).toEqual([true, true, false, false]);
	});
});
