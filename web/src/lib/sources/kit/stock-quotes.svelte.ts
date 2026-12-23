// What the assets of stock cards trade at (`StockCard.svelte`): one answer an asset, shared by
// every card that names it, asked of the server while a card shows it and again when it has
// grown old. A stored post holds no price, and nothing is asked for a card nobody sees.

import { browser } from '$app/env';
import { untrack } from 'svelte';

import { api, ApiError } from '#lib/api/client.ts';
import type { StockQuote } from '#lib/api/types.ts';
import { quotePath, stockQuote, type ShownQuote, type ShownStock } from './stock';

/** How old an answer may grow while a card shows it: as long as the server keeps X's. */
export const QUOTE_FRESH_MS = 5 * 60_000;
/** How often the answers of the cards showing are looked at for their age. */
export const QUOTE_CHECK_MS = 60_000;
/** How long after a failed request the next one waits, when the server names no time. */
export const QUOTE_RETRY_MS = 60_000;
/** The shortest and the longest a request is put off after one that failed. */
export const QUOTE_MIN_WAIT_MS = 15_000;
export const QUOTE_MAX_WAIT_MS = 15 * 60_000;
/** The most assets remembered; those no card shows are forgotten first. */
export const MAX_QUOTES_KEPT = 200;

/** Asks the server for the quote at `path` (`quotePath`). */
export type FetchQuote = (path: string) => Promise<StockQuote>;

/** What one asset trades at, as the cards naming it show it. */
export class WatchedQuote {
	/** The last answer that told anything; none yet, or none to be had. */
	quote = $state.raw<ShownQuote>();
	/** Whether the first answer is still awaited: a card holds its place meanwhile. */
	pending = $state(true);
	/** How many cards show it. */
	watchers = 0;
	/** When to ask next, in ms since the epoch: at once, at first. */
	dueAt = 0;
	asking = false;

	constructor(readonly path: string) {}
}

/** The quotes of the assets that cards name. One per page (`stockQuotes`). */
export class StockQuotes {
	#quotes = new Map<string, WatchedQuote>();
	#watchers = 0;
	#timer: ReturnType<typeof setInterval> | undefined;
	#fetch: FetchQuote;
	#now: () => number;

	constructor(fetch: FetchQuote, now: () => number = Date.now) {
		this.#fetch = fetch;
		this.#now = now;
	}

	/**
	 * The quote of `stock`, or `undefined` for one nothing tells the price of. The same object
	 * for every card naming the asset. Nothing is asked for it until a card `watch`es it. On
	 * the server each call makes one of its own, which lasts for one page render.
	 */
	of(stock: Pick<ShownStock, 'symbol' | 'quotes'>): WatchedQuote | undefined {
		const path = quotePath(stock);
		if (!path) return undefined;
		if (!browser) return new WatchedQuote(path);
		let quote = this.#quotes.get(path);
		if (!quote) {
			quote = new WatchedQuote(path);
			this.#quotes.set(path, quote);
			this.#trim();
		}
		return quote;
	}

	/**
	 * Has `quote` asked for, and kept fresh, until the function it returns is called: for a
	 * card's `$effect`, while the card shows.
	 */
	watch(quote: WatchedQuote): () => void {
		return untrack(() => {
			quote.watchers += 1;
			this.#watchers += 1;
			this.#timer ??= setInterval(() => this.#refresh(), QUOTE_CHECK_MS);
			if (this.#now() >= quote.dueAt) void this.#ask(quote);
			let watching = true;
			return () => {
				if (!watching) return;
				watching = false;
				quote.watchers -= 1;
				this.#watchers -= 1;
				if (this.#watchers === 0) {
					clearInterval(this.#timer);
					this.#timer = undefined;
				}
			};
		});
	}

	/** Asks again for what the cards showing have had for too long, while the page shows. */
	#refresh() {
		if (typeof document !== 'undefined' && document.hidden) return;
		const now = this.#now();
		for (const quote of this.#quotes.values()) {
			if (quote.watchers > 0 && now >= quote.dueAt) void this.#ask(quote);
		}
	}

	async #ask(quote: WatchedQuote) {
		if (quote.asking) return;
		quote.asking = true;
		try {
			quote.quote = stockQuote(await this.#fetch(quote.path));
			quote.dueAt = this.#now() + QUOTE_FRESH_MS;
		} catch (error) {
			const status = error instanceof ApiError ? error.status : 0;
			if (status === 404) {
				// Nothing is known of the asset: no older answer stands either.
				quote.quote = undefined;
				quote.dueAt = this.#now() + QUOTE_FRESH_MS;
			} else {
				// A rate limit, or the server out of reach: what was shown stays.
				const told = error instanceof ApiError ? error.retryAfterMs : undefined;
				const wait = Math.min(
					Math.max(told ?? QUOTE_RETRY_MS, QUOTE_MIN_WAIT_MS),
					QUOTE_MAX_WAIT_MS
				);
				quote.dueAt = this.#now() + wait;
			}
		} finally {
			quote.asking = false;
			quote.pending = false;
		}
	}

	/** Forgets the oldest quotes no card shows, down to `MAX_QUOTES_KEPT`. */
	#trim() {
		if (this.#quotes.size <= MAX_QUOTES_KEPT) return;
		for (const [path, quote] of this.#quotes) {
			if (this.#quotes.size <= MAX_QUOTES_KEPT) break;
			if (quote.watchers === 0) this.#quotes.delete(path);
		}
	}
}

/** The page's quotes, asked of the Overlord server. */
export const stockQuotes = new StockQuotes((path) => api.stockQuote(path));
