// Client-side state of one feed: items (newest first), status and paging.
// Stores are shared: every widget showing the same feed uses one store and one
// WebSocket subscription.

import { api, cursorFor, errorMessage } from '#lib/api/client.ts';
import type { FeedItem, FeedItemsPage, FeedMessage } from '#lib/api/types.ts';
import { LiveStore, sharedStores } from './live.svelte';
import { compareItems, mergeItems, newerOrEqual } from './merge';

/** Items loaded per page, the first page included. */
export const FEED_PAGE_SIZE = 50;
const PAGE_SIZE = FEED_PAGE_SIZE;
/** Items kept in memory per feed; older ones are dropped and re-fetched on demand. */
const MAX_ITEMS = 1000;

/**
 * A `LiveStore` (`live.svelte.ts`: `retain`, `status`, `loading`, `error`), where `loading` is
 * true until the first page has loaded (or failed) and `error` says why the newest page or the
 * live connection failed.
 */
export class FeedStore extends LiveStore {
	items = $state.raw<FeedItem[]>([]);
	loadingMore = $state(false);
	hasMore = $state(true);
	/** Why the last "load older" request failed; cleared by the next success. */
	loadMoreError = $state<string | null>(null);

	#holds = 0;
	#refreshing = false;
	#refreshQueued = false;
	#arrivalListeners = new Set<(items: FeedItem[]) => void>();

	/** `seed`: the newest page, as the page was rendered with it (see `DashboardStore.start`). */
	constructor(feedId: string, seed?: FeedItemsPage) {
		super(feedId, seed !== undefined);
		if (seed) {
			this.items = seed.items;
			this.hasMore = seed.next_cursor !== null;
		}
	}

	/**
	 * Calls `listener` with the items each live push adds to the list (newest first): items
	 * it did not hold, not updates of items it holds, nor items older than its window (which
	 * it drops). Items a reload brings in (on reconnect or `resync`) are not reported, nor are
	 * pushes before the first page has loaded. Returns the function that stops it.
	 */
	onArrival(listener: (items: FeedItem[]) => void): () => void {
		this.#arrivalListeners.add(listener);
		return () => this.#arrivalListeners.delete(listener);
	}

	/** Prevents trimming while a reader is scrolled into the list. Returns the release function. */
	hold(): () => void {
		this.#holds += 1;
		let released = false;
		return () => {
			if (released) return;
			released = true;
			this.#holds -= 1;
			this.#trim();
		};
	}

	/**
	 * Loads the newest items and merges them in. If more items arrived than one page holds
	 * (after a reconnect, a `resync` or a long sleep), it keeps paging until it reaches the
	 * items already loaded, so the list never has a hole. If that would take more than
	 * `MAX_ITEMS`, the list restarts from the newest items instead.
	 */
	async refresh(): Promise<void> {
		if (this.#refreshing) {
			this.#refreshQueued = true;
			return;
		}
		this.#refreshing = true;
		try {
			// The fetched pages must reach the newest item loaded so far; items pushed
			// while they load are live and need no catching up.
			const loadedNewest = this.items[0];
			const page = await api.feedItems(this.feedId, { limit: PAGE_SIZE });
			let fetched = page.items;
			let more = page.next_cursor !== null;
			// True while everything fetched is newer than everything loaded (no overlap yet).
			const gap = () => {
				const oldest = fetched.at(-1);
				return more && !!loadedNewest && !!oldest && compareItems(oldest, loadedNewest) < 0;
			};
			while (gap() && fetched.length < MAX_ITEMS) {
				const next = await api.feedItems(this.feedId, {
					cursor: cursorFor(fetched.at(-1)!),
					limit: PAGE_SIZE
				});
				fetched = [...fetched, ...next.items];
				more = next.next_cursor !== null;
			}
			if (!loadedNewest || gap()) {
				// First load, or too far behind: start over from the newest items
				// (keeping any pushed while loading).
				const head = fetched[0];
				this.items = head ? mergeItems(newerOrEqual(this.items, head), fetched) : this.items;
				this.hasMore = more;
				this.loadMoreError = null;
			} else {
				// `fetched` runs contiguously from the newest item into the loaded ones.
				this.items = mergeItems(this.items, fetched);
			}
			this.error = null;
		} catch (error) {
			this.error = errorMessage(error);
		} finally {
			this.loading = false;
			this.#refreshing = false;
			this.#trim();
		}
		if (this.#refreshQueued) {
			this.#refreshQueued = false;
			await this.refresh();
		}
	}

	/** Loads the next older page. */
	async loadMore(): Promise<void> {
		const last = this.items.at(-1);
		if (this.loadingMore || !this.hasMore || !last) return;
		this.loadingMore = true;
		try {
			const page = await api.feedItems(this.feedId, { cursor: cursorFor(last), limit: PAGE_SIZE });
			this.items = mergeItems(this.items, page.items);
			this.hasMore = page.next_cursor !== null;
			this.loadMoreError = null;
		} catch (error) {
			this.loadMoreError = errorMessage(error);
		} finally {
			this.loadingMore = false;
		}
	}

	protected pushed(message: FeedMessage) {
		if (message.type === 'items') this.#mergeLive(message.items);
	}

	/**
	 * Merges pushed items. While older items remain on the server, the loaded list is a window
	 * ending at its oldest item, and `loadMore` pages on from there. A pushed item older than
	 * that (an update to an item not loaded yet) is dropped: kept, it would become the paging
	 * cursor and the items between would never load. Paging fetches its current version later.
	 */
	#mergeLive(incoming: readonly FeedItem[]) {
		const boundary = this.hasMore ? this.items.at(-1) : undefined;
		const before = this.items;
		const merged = mergeItems(before, incoming);
		this.items = boundary ? newerOrEqual(merged, boundary) : merged;
		this.#trim();
		if (this.#arrivalListeners.size > 0 && !this.loading) this.#announce(before, incoming);
	}

	/** Reports the items of `incoming` that `before` lacked and the list now holds. */
	#announce(before: readonly FeedItem[], incoming: readonly FeedItem[]) {
		const held = new Set(before.map((item) => item.id));
		const kept = new Set(this.items.map((item) => item.id));
		const added = incoming
			.filter((item) => !held.has(item.id) && kept.has(item.id))
			.toSorted(compareItems);
		if (added.length === 0) return;
		for (const listener of this.#arrivalListeners) listener(added);
	}

	#trim() {
		if (this.#holds > 0 || this.items.length <= MAX_ITEMS) return;
		this.items = this.items.slice(0, MAX_ITEMS);
		this.hasMore = true;
	}
}

/**
 * The shared store for a feed. Call `retain()` while using it. A store made now starts with
 * `seed`, if given. On the server every call makes a store of its own, which lasts for one
 * page render: nothing is shared between requests.
 */
export const feedStore: (feedId: string, seed?: FeedItemsPage) => FeedStore = sharedStores(
	(feedId, seed) => new FeedStore(feedId, seed)
);
