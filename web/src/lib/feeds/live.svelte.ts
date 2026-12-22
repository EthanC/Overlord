// What the stores of a feed's data share (`FeedStore`: its items; `ListStore`: a list source's
// list): one WebSocket subscription while a widget uses the store, the feed's status, and
// "subscribe, then fetch": the data is loaded when the subscription starts and again whenever
// the server says the client fell behind, so nothing pushed in between is lost.

import { browser } from '$app/env';
import { untrack } from 'svelte';

import { realtime } from '#lib/api/realtime.svelte.ts';
import type { FeedMessage, FeedStatus } from '#lib/api/types.ts';

/** What the registry a store belongs to does when its last user lets go of it. */
const forget = new WeakMap<LiveStore, () => void>();

export abstract class LiveStore {
	readonly feedId: string;

	status = $state.raw<FeedStatus | null>(null);
	/** True until the data has loaded (or failed) once. */
	loading = $state(true);
	/** Why loading the data or the live connection failed. */
	error = $state<string | null>(null);

	#refs = 0;
	#unsubscribe: (() => void) | null = null;
	/** Holds the data the page was rendered with, which needs no loading when retained. */
	#seeded: boolean;

	/** `seeded`: the store starts with the data the page was rendered with. */
	constructor(feedId: string, seeded: boolean) {
		this.feedId = feedId;
		this.#seeded = seeded;
		if (seeded) this.loading = false;
	}

	/**
	 * Starts live updates while at least one user holds the store. Returns the release function.
	 * Safe to call from `$effect`: nothing read here becomes a dependency of the effect, so
	 * loading data does not re-run it (which would release and retain again, endlessly).
	 */
	retain(): () => void {
		if (this.#refs++ === 0) {
			untrack(() => {
				this.#unsubscribe = realtime.subscribe(this.feedId, (message) => this.#onMessage(message));
				// Load right away; the `subscribed` reply loads again, which closes the gap between
				// this fetch (or the page's rendering, for a seeded store) and live delivery.
				if (!this.#seeded) void this.refresh();
				this.#seeded = false;
			});
		}
		let released = false;
		return () => {
			if (released) return;
			released = true;
			if (--this.#refs === 0) {
				this.#unsubscribe?.();
				this.#unsubscribe = null;
				this.released();
				forget.get(this)?.();
			}
		};
	}

	/** Loads the data as the server has it now, and sets `loading` and `error` by how it went. */
	abstract refresh(): Promise<void>;

	/** Takes a message that carries the feed's data, pushed live: `items` or `list`. */
	protected abstract pushed(message: FeedMessage): void;

	/** The last user let go of the store: the place to stop what is still under way. */
	protected released(): void {}

	#onMessage(message: FeedMessage) {
		switch (message.type) {
			case 'subscribed':
				this.status = message.status;
				void this.refresh();
				break;
			case 'status':
				this.status = message.status;
				break;
			case 'resync':
				void this.refresh();
				break;
			case 'error':
				this.error = message.message;
				this.loading = false;
				break;
			default:
				this.pushed(message);
		}
	}
}

/**
 * The shared stores of one kind: the function that gives a feed's store, made by `create` when
 * nobody holds one, with `seed` if given. A store is forgotten when its last user releases it.
 * On the server every call makes a store of its own, which lasts for one page render: nothing
 * is shared between requests.
 */
export function sharedStores<S extends LiveStore, Seed>(
	create: (feedId: string, seed?: Seed) => S
): (feedId: string, seed?: Seed) => S {
	const stores = new Map<string, S>();
	return (feedId, seed) => {
		if (!browser) return create(feedId, seed);
		let store = stores.get(feedId);
		if (!store) {
			const made = (store = create(feedId, seed));
			stores.set(feedId, made);
			forget.set(made, () => {
				if (stores.get(feedId) === made) stores.delete(feedId);
			});
		}
		return store;
	};
}
