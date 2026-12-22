// Client-side state of a list source's feed: its current list (in the source's order),
// status and loading state. A list is replaced whole: the server pushes every new one
// (`list` messages), and the store loads it over REST when it subscribes, reconnects or
// falls behind. Stores are shared: every widget showing the same feed uses one store and
// one WebSocket subscription.

import { api, errorMessage } from '#lib/api/client.ts';
import type { FeedList, FeedMessage, ListItem } from '#lib/api/types.ts';
import { LiveStore, sharedStores } from './live.svelte';

/**
 * A `LiveStore` (`live.svelte.ts`: `retain`, `status`, `loading`, `error`), where `loading` is
 * true until the list has loaded (or failed) once and `error` says why loading it or the live
 * connection failed.
 */
export class ListStore extends LiveStore {
	items = $state.raw<ListItem[]>([]);
	/** When the source last changed the list; `null` before its first. */
	updatedAt = $state<string | null>(null);

	#controller: AbortController | null = null;

	/** `seed`: the list, as the page was rendered with it (see `DashboardStore.start`). */
	constructor(feedId: string, seed?: FeedList) {
		super(feedId, seed !== undefined);
		if (seed) {
			this.items = seed.items;
			this.updatedAt = seed.updated_at;
		}
	}

	/** Loads the current list. A newer load (or a pushed list) wins over an older one. */
	async refresh(): Promise<void> {
		this.#controller?.abort();
		const controller = (this.#controller = new AbortController());
		try {
			const list = await api.feedList(this.feedId, controller.signal);
			if (controller.signal.aborted) return;
			this.#apply(list.items, list.updated_at);
			this.error = null;
		} catch (error) {
			if (controller.signal.aborted) return;
			this.error = errorMessage(error);
		} finally {
			if (this.#controller === controller) {
				this.#controller = null;
				this.loading = false;
			}
		}
	}

	protected pushed(message: FeedMessage) {
		if (message.type !== 'list') return;
		// The pushed list is the newest: a load still in flight would be older.
		this.#controller?.abort();
		this.#controller = null;
		this.#apply(message.list.items, message.list.updated_at);
		this.error = null;
		this.loading = false;
	}

	protected override released() {
		this.#controller?.abort();
	}

	/**
	 * Takes `items` unless they are older than the list shown, or the list shown itself: a
	 * source's list changes only with its `updated_at`, and a reload mostly brings back the
	 * one shown, whose rows then need not render again.
	 */
	#apply(items: ListItem[], updatedAt: string | null) {
		if (updatedAt && updatedAt === this.updatedAt) return;
		if (updatedAt && this.updatedAt && Date.parse(updatedAt) < Date.parse(this.updatedAt)) return;
		this.items = items;
		this.updatedAt = updatedAt;
	}
}

/**
 * The shared list store for a feed. Call `retain()` while using it. A store made now starts
 * with `seed`, if given. On the server every call makes a store of its own, which lasts for
 * one page render: nothing is shared between requests.
 */
export const listStore: (feedId: string, seed?: FeedList) => ListStore = sharedStores(
	(feedId, seed) => new ListStore(feedId, seed)
);
