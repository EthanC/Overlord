import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type * as Client from '#lib/api/client.ts';
import type * as Realtime from '#lib/api/realtime.svelte.ts';
import type { FeedItem, FeedItemsPage, FeedItemsQuery, FeedMessage } from '#lib/api/types.ts';

vi.mock('#lib/api/client.ts', async (importOriginal) => {
	const original = await importOriginal<typeof Client>();
	return { ...original, api: { feedItems: vi.fn<typeof Client.api.feedItems>() } };
});
vi.mock('#lib/api/realtime.svelte.ts', () => ({
	realtime: { subscribe: vi.fn<typeof Realtime.realtime.subscribe>() }
}));

const { api } = await import('#lib/api/client.ts');
const { realtime } = await import('#lib/api/realtime.svelte.ts');
const { FeedStore } = await import('./store.svelte');

const feedItems = vi.mocked(api.feedItems);
const subscribe = vi.mocked(realtime.subscribe);

const item = (id: number, payload: FeedItem['payload'] = {}): FeedItem => ({
	id,
	external_id: `e${id}`,
	published_at: new Date(Date.UTC(2026, 0, 1) + id * 1000).toISOString(),
	payload
});
const range = (from: number, to: number) =>
	Array.from({ length: to - from + 1 }, (_, i) => item(to - i));
const ids = (items: readonly FeedItem[]) => items.map((i) => i.id);
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

/** A fake server holding `server` (newest first), paging like the real one. */
let server: FeedItem[] = [];
let handler: ((message: FeedMessage) => void) | undefined;

function page(query: FeedItemsQuery = {}): FeedItemsPage {
	const limit = query.limit ?? 50;
	let start = 0;
	if (query.cursor) {
		const id = Number(query.cursor.slice(query.cursor.lastIndexOf('_') + 1));
		start = server.findIndex((i) => i.id < id);
		if (start === -1) start = server.length;
	}
	const items = server.slice(start, start + limit);
	const more = start + limit < server.length;
	return { items, next_cursor: more ? `${items.at(-1)!.published_at}_${items.at(-1)!.id}` : null };
}

let feedCount = 0;
function newStore() {
	return new FeedStore(`feed-${++feedCount}`);
}

beforeEach(() => {
	server = [];
	handler = undefined;
	feedItems.mockReset().mockImplementation(async (_id, query) => {
		// A request loop fails the test instead of running out of memory.
		if (feedItems.mock.calls.length > 100) throw new Error('too many requests');
		return page(query);
	});
	subscribe.mockReset().mockImplementation((_id, onMessage) => {
		handler = onMessage;
		return () => {};
	});
});

afterEach(() => vi.restoreAllMocks());

describe('FeedStore.retain', () => {
	it('loads once when retained from an effect, even though loading changes the items', async () => {
		server = range(1, 3);
		const store = newStore();
		const cleanup = $effect.root(() => {
			$effect(() => store.retain());
		});
		flushSync();
		for (let i = 0; i < 5; i++) {
			await settle();
			flushSync();
		}
		expect(ids(store.items)).toEqual([3, 2, 1]);
		expect(feedItems).toHaveBeenCalledTimes(1);
		expect(subscribe).toHaveBeenCalledTimes(1);
		cleanup();
	});
});

describe('FeedStore.refresh', () => {
	it('pages until it reaches the loaded items, leaving no hole', async () => {
		server = range(1, 60);
		const store = newStore();
		store.retain();
		await settle();
		expect(ids(store.items)).toEqual(ids(range(11, 60)));
		expect(store.hasMore).toBe(true);

		// 140 items arrive while the client is disconnected.
		server = range(1, 200);
		handler?.({ type: 'resync', feed_id: store.feedId });
		await settle();
		expect(ids(store.items)).toEqual(ids(range(11, 200)));
		expect(store.hasMore).toBe(true);
	});

	it('starts over from the newest items when too far behind', async () => {
		server = range(1, 60);
		const store = newStore();
		store.retain();
		await settle();

		server = range(1, 2000);
		await store.refresh();
		expect(ids(store.items)).toEqual(ids(range(1001, 2000)));
		expect(store.hasMore).toBe(true);
	});

	it('knows when the first page is the whole feed', async () => {
		server = range(1, 10);
		const store = newStore();
		store.retain();
		await settle();
		expect(store.hasMore).toBe(false);
		expect(store.loading).toBe(false);
	});
});

describe('FeedStore.loadMore', () => {
	it('reports a failure separately and clears it on the next success', async () => {
		server = range(1, 60);
		const store = newStore();
		store.retain();
		await settle();

		feedItems.mockRejectedValueOnce(new Error('offline'));
		await store.loadMore();
		expect(store.loadMoreError).toBe('offline');
		expect(store.error).toBeNull();

		await store.loadMore();
		expect(store.loadMoreError).toBeNull();
		expect(ids(store.items)).toEqual(ids(range(1, 60)));
		expect(store.hasMore).toBe(false);
	});
});

describe('live items', () => {
	it('ignores updates to items older than the loaded window', async () => {
		server = range(1, 60);
		const store = newStore();
		store.retain();
		await settle();

		handler?.({
			type: 'items',
			feed_id: store.feedId,
			items: [item(5, { v: 2 }), item(20, { v: 2 }), item(61)]
		});
		expect(store.items[0]?.id).toBe(61);
		expect(store.items.find((i) => i.id === 20)?.payload).toEqual({ v: 2 });
		expect(store.items.some((i) => i.id === 5)).toBe(false);
		expect(store.items.at(-1)?.id).toBe(11);

		// Paging on from the window's end still reaches every older item.
		await store.loadMore();
		expect(ids(store.items)).toEqual(ids(range(1, 61)));
	});
});

describe('a store seeded with the page the server rendered', () => {
	const status = {
		state: 'ok',
		message: null,
		due_at: null,
		updated_at: new Date(0).toISOString()
	} as const;

	it('shows the seed at once and loads only when the subscription starts', async () => {
		server = range(1, 60);
		const store = new FeedStore(`feed-${++feedCount}`, page({ limit: 50 }));
		expect(ids(store.items)).toEqual(ids(range(11, 60)));
		expect(store.loading).toBe(false);
		expect(store.hasMore).toBe(true);

		const release = store.retain();
		await settle();
		expect(feedItems).not.toHaveBeenCalled();

		// Items that arrived between the page's rendering and the subscription are caught up.
		server = range(1, 62);
		handler?.({ type: 'subscribed', feed_id: store.feedId, status });
		await settle();
		expect(ids(store.items)).toEqual(ids(range(11, 62)));
		release();
	});

	it('loads as usual when retained again', async () => {
		server = range(1, 5);
		const store = new FeedStore(`feed-${++feedCount}`, page());
		store.retain()();
		expect(feedItems).not.toHaveBeenCalled();
		const release = store.retain();
		await settle();
		expect(feedItems).toHaveBeenCalledOnce();
		release();
	});
});

/** A retained store that has loaded `items`. */
async function loaded(items: FeedItem[]) {
	server = items;
	const store = newStore();
	const release = store.retain();
	await settle();
	return { store, release };
}

describe('FeedStore.onArrival', () => {
	it('reports items a push adds, newest first, but not updates of held items', async () => {
		const { store, release } = await loaded(range(1, 3));
		const arrivals: number[][] = [];
		store.onArrival((items) => arrivals.push(ids(items)));
		handler!({
			type: 'items',
			feed_id: store.feedId,
			items: [item(4), item(5), item(2, { v: 2 })]
		});
		expect(arrivals).toEqual([[5, 4]]);
		handler!({ type: 'items', feed_id: store.feedId, items: [item(3, { v: 2 })] });
		expect(arrivals).toEqual([[5, 4]]);
		release();
	});

	it('does not report items older than the loaded window, nor after it stops', async () => {
		const { store, release } = await loaded(range(1, 60));
		const arrivals: number[][] = [];
		const stop = store.onArrival((items) => arrivals.push(ids(items)));
		// Item 1 is beyond the first page (11..60): the store drops it.
		handler!({ type: 'items', feed_id: store.feedId, items: [item(1, { v: 2 })] });
		expect(arrivals).toEqual([]);
		stop();
		handler!({ type: 'items', feed_id: store.feedId, items: [item(61)] });
		expect(arrivals).toEqual([]);
		release();
	});

	it('does not report items a reload brings in', async () => {
		const { store, release } = await loaded(range(1, 3));
		const arrivals: number[][] = [];
		store.onArrival((items) => arrivals.push(ids(items)));
		server = range(1, 6);
		handler!({ type: 'resync', feed_id: store.feedId });
		await settle();
		expect(ids(store.items)).toEqual([6, 5, 4, 3, 2, 1]);
		expect(arrivals).toEqual([]);
		release();
	});
});
