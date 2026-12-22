import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type * as Client from '#lib/api/client.ts';
import type * as Realtime from '#lib/api/realtime.svelte.ts';
import type { FeedList, FeedMessage, ListItem } from '#lib/api/types.ts';

vi.mock('#lib/api/client.ts', async (importOriginal) => {
	const original = await importOriginal<typeof Client>();
	return { ...original, api: { feedList: vi.fn<typeof Client.api.feedList>() } };
});
vi.mock('#lib/api/realtime.svelte.ts', () => ({
	realtime: { subscribe: vi.fn<typeof Realtime.realtime.subscribe>() }
}));

const { api } = await import('#lib/api/client.ts');
const { realtime } = await import('#lib/api/realtime.svelte.ts');
const { listStore } = await import('./list.svelte');

const feedList = vi.mocked(api.feedList);
const subscribe = vi.mocked(realtime.subscribe);

const items = (...ids: string[]): ListItem[] => ids.map((id) => ({ id }));
const at = (second: number) => new Date(Date.UTC(2026, 0, 1, 0, 0, second)).toISOString();
const list = (second: number | null, ...ids: string[]): FeedList => ({
	items: items(...ids),
	updated_at: second === null ? null : at(second)
});
const ids = (shown: readonly ListItem[]) => shown.map((item) => item.id);
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

let server: FeedList = list(null);
let handler: ((message: FeedMessage) => void) | undefined;
let unsubscribed = 0;
let feedCount = 0;
const newStore = () => listStore(`list-${++feedCount}`);

beforeEach(() => {
	server = list(null);
	handler = undefined;
	unsubscribed = 0;
	feedList.mockReset().mockImplementation(async () => server);
	subscribe.mockReset().mockImplementation((_id, onMessage) => {
		handler = onMessage;
		return () => (unsubscribed += 1);
	});
});

afterEach(() => vi.restoreAllMocks());

describe('ListStore', () => {
	it('loads the list when retained and shares one store per feed', async () => {
		server = list(1, 'a', 'b');
		const store = newStore();
		expect(listStore(store.feedId)).toBe(store);
		const release = store.retain();
		expect(store.loading).toBe(true);
		await settle();
		expect(ids(store.items)).toEqual(['a', 'b']);
		expect(store.updatedAt).toBe(at(1));
		expect(store.loading).toBe(false);
		release();
		expect(unsubscribed).toBe(1);
		// Released, the store is forgotten: the next user gets a new one.
		expect(listStore(store.feedId)).not.toBe(store);
	});

	it('replaces the list with each pushed one and reloads on subscribe and resync', async () => {
		const store = newStore();
		store.retain();
		await settle();
		expect(store.items).toEqual([]);

		handler!({ type: 'list', feed_id: store.feedId, list: list(2, 'c', 'a') });
		expect(ids(store.items)).toEqual(['c', 'a']);

		server = list(3, 'b');
		handler!({ type: 'resync', feed_id: store.feedId });
		await settle();
		expect(ids(store.items)).toEqual(['b']);

		server = list(4, 'd');
		handler!({
			type: 'subscribed',
			feed_id: store.feedId,
			status: { state: 'ok', message: null, due_at: null, updated_at: at(4) }
		});
		await settle();
		expect(ids(store.items)).toEqual(['d']);
		expect(store.status?.state).toBe('ok');
	});

	it('keeps a pushed list over an older one still loading', async () => {
		const pending = Promise.withResolvers<FeedList>();
		feedList.mockImplementation(() => pending.promise);
		const store = newStore();
		store.retain();
		handler!({ type: 'list', feed_id: store.feedId, list: list(5, 'new') });
		pending.resolve(list(4, 'old'));
		await settle();
		expect(ids(store.items)).toEqual(['new']);

		// A load that returns an older list than the one shown is ignored too.
		feedList.mockImplementation(async () => list(3, 'older'));
		await store.refresh();
		expect(ids(store.items)).toEqual(['new']);
	});

	it('reports a failed load and keeps the list', async () => {
		server = list(1, 'a');
		const store = newStore();
		store.retain();
		await settle();
		feedList.mockRejectedValue(new Error('offline'));
		await store.refresh();
		expect(store.error).toBe('offline');
		expect(ids(store.items)).toEqual(['a']);
		handler!({ type: 'list', feed_id: store.feedId, list: list(2, 'b') });
		expect(store.error).toBeNull();
	});
});

describe('a list store seeded with the list the server rendered', () => {
	it('shows the seed at once and loads only when the subscription starts', async () => {
		const store = listStore(`list-${++feedCount}`, list(1, 'a', 'b'));
		expect(ids(store.items)).toEqual(['a', 'b']);
		expect(store.loading).toBe(false);
		const release = store.retain();
		await settle();
		expect(feedList).not.toHaveBeenCalled();

		server = list(2, 'b', 'a');
		handler?.({
			type: 'subscribed',
			feed_id: store.feedId,
			status: { state: 'ok', message: null, due_at: null, updated_at: at(2) }
		});
		await settle();
		expect(ids(store.items)).toEqual(['b', 'a']);
		release();
	});

	it('keeps the store it shares: a seed only starts a new one', () => {
		const store = newStore();
		expect(listStore(store.feedId, list(1, 'z'))).toBe(store);
		expect(store.items).toEqual([]);
	});
});
