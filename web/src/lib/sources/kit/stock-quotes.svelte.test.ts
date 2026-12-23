import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { ApiError } from '#lib/api/client.ts';
import type { StockQuote } from '#lib/api/types.ts';
import {
	MAX_QUOTES_KEPT,
	QUOTE_CHECK_MS,
	QUOTE_FRESH_MS,
	QUOTE_MAX_WAIT_MS,
	QUOTE_MIN_WAIT_MS,
	QUOTE_RETRY_MS,
	StockQuotes
} from './stock-quotes.svelte.ts';

const SPCX = { symbol: 'SPCX', quotes: 'x' };
const QUOTE: StockQuote = {
	price: 150.35,
	currency: 'USD',
	change_percent: -0.94,
	points: [151, 150.35]
};

/** A fetcher that answers each path with what `answers` has for it, and counts the asking. */
function fetcher(answers: Record<string, StockQuote | Error>) {
	const asked: string[] = [];
	const fetch = async (path: string): Promise<StockQuote> => {
		asked.push(path);
		const answer = answers[path] ?? new ApiError(404, 'not_found', 'Stock not found');
		if (answer instanceof Error) throw answer;
		return answer;
	};
	return { asked, fetch, answers };
}

beforeEach(() => vi.useFakeTimers({ now: 0 }));
afterEach(() => vi.useRealTimers());

/** Lets the requests under way answer. */
const settle = () => vi.advanceTimersByTimeAsync(0);

describe('StockQuotes', () => {
	it('gives every card naming an asset the same quote, and none where nothing tells the price', () => {
		const quotes = new StockQuotes(fetcher({}).fetch);
		expect(quotes.of(SPCX)).toBe(quotes.of({ symbol: 'SPCX', quotes: 'x' }));
		expect(quotes.of(SPCX)).not.toBe(quotes.of({ symbol: 'SPCX', quotes: 'demo' }));
		expect(quotes.of({ symbol: 'SPCX' })).toBeUndefined();
	});

	it('asks nothing until a card shows the asset, then once for all of them', async () => {
		const { asked, fetch } = fetcher({ '/stocks/x/SPCX': QUOTE });
		const quotes = new StockQuotes(fetch);
		const quote = quotes.of(SPCX)!;
		expect(asked).toEqual([]);
		expect(quote.pending).toBe(true);

		const first = quotes.watch(quote);
		const second = quotes.watch(quote);
		await settle();
		expect(asked).toEqual(['/stocks/x/SPCX']);
		expect(quote.pending).toBe(false);
		expect(quote.quote).toMatchObject({ price: 150.35, change: -0.94, tone: 'down' });
		first();
		second();
	});

	it('asks again once the answer is old, while a card shows it', async () => {
		const { asked, fetch, answers } = fetcher({ '/stocks/x/SPCX': QUOTE });
		const quotes = new StockQuotes(fetch);
		const quote = quotes.of(SPCX)!;
		const stop = quotes.watch(quote);
		await settle();

		await vi.advanceTimersByTimeAsync(QUOTE_FRESH_MS - QUOTE_CHECK_MS);
		expect(asked).toHaveLength(1);

		answers['/stocks/x/SPCX'] = { ...QUOTE, price: 151 };
		await vi.advanceTimersByTimeAsync(QUOTE_CHECK_MS);
		expect(asked).toHaveLength(2);
		expect(quote.quote?.price).toBe(151);

		// Nobody shows it: it is left as it is.
		stop();
		await vi.advanceTimersByTimeAsync(QUOTE_FRESH_MS * 3);
		expect(asked).toHaveLength(2);
		expect(vi.getTimerCount()).toBe(0);
	});

	it('asks at once for a card that comes back to an old answer, and not to a fresh one', async () => {
		const { asked, fetch } = fetcher({ '/stocks/x/SPCX': QUOTE });
		const quotes = new StockQuotes(fetch);
		const quote = quotes.of(SPCX)!;
		quotes.watch(quote)();
		await settle();
		expect(asked).toHaveLength(1);

		quotes.watch(quote)();
		await settle();
		expect(asked).toHaveLength(1);

		await vi.advanceTimersByTimeAsync(QUOTE_FRESH_MS);
		quotes.watch(quote)();
		await settle();
		expect(asked).toHaveLength(2);
	});

	it('has no quote for an asset the server knows nothing of', async () => {
		const { asked, fetch, answers } = fetcher({ '/stocks/x/SPCX': QUOTE });
		const quotes = new StockQuotes(fetch);
		const quote = quotes.of(SPCX)!;
		const stop = quotes.watch(quote);
		await settle();
		expect(quote.quote).toBeDefined();

		delete answers['/stocks/x/SPCX'];
		await vi.advanceTimersByTimeAsync(QUOTE_FRESH_MS);
		expect(asked).toHaveLength(2);
		expect(quote.quote).toBeUndefined();
		expect(quote.pending).toBe(false);
		stop();
	});

	it('keeps what it showed through a rate limit, and waits as long as the server said', async () => {
		const { asked, fetch, answers } = fetcher({ '/stocks/x/SPCX': QUOTE });
		const quotes = new StockQuotes(fetch);
		const quote = quotes.of(SPCX)!;
		const stop = quotes.watch(quote);
		await settle();

		answers['/stocks/x/SPCX'] = new ApiError(503, 'unavailable', 'Rate limited', 8 * 60_000);
		await vi.advanceTimersByTimeAsync(QUOTE_FRESH_MS);
		expect(asked).toHaveLength(2);
		expect(quote.quote?.price).toBe(150.35);

		await vi.advanceTimersByTimeAsync(7 * 60_000);
		expect(asked).toHaveLength(2);
		answers['/stocks/x/SPCX'] = { ...QUOTE, price: 152 };
		await vi.advanceTimersByTimeAsync(60_000);
		expect(asked).toHaveLength(3);
		expect(quote.quote?.price).toBe(152);
		stop();
	});

	it('shows the asset alone when the first answer fails, and tries again in a while', async () => {
		const { asked, fetch, answers } = fetcher({
			'/stocks/x/SPCX': new ApiError(0, 'network', 'Failed to fetch')
		});
		const quotes = new StockQuotes(fetch);
		const quote = quotes.of(SPCX)!;
		const stop = quotes.watch(quote);
		await settle();
		expect(quote.pending).toBe(false);
		expect(quote.quote).toBeUndefined();

		answers['/stocks/x/SPCX'] = QUOTE;
		await vi.advanceTimersByTimeAsync(QUOTE_RETRY_MS);
		expect(asked).toHaveLength(2);
		expect(quote.quote?.price).toBe(150.35);
		stop();
	});

	it('waits neither too briefly nor too long after a failure', async () => {
		const { asked, fetch, answers } = fetcher({
			'/stocks/x/SPCX': new ApiError(503, 'unavailable', 'Rate limited', 0)
		});
		const quotes = new StockQuotes(fetch);
		const quote = quotes.of(SPCX)!;
		quotes.watch(quote)();
		await settle();
		expect(quote.dueAt).toBe(QUOTE_MIN_WAIT_MS);

		answers['/stocks/x/SPCX'] = new ApiError(503, 'unavailable', 'Rate limited', 24 * 3_600_000);
		await vi.advanceTimersByTimeAsync(QUOTE_MIN_WAIT_MS);
		quotes.watch(quote)();
		await settle();
		expect(asked).toHaveLength(2);
		expect(quote.dueAt).toBe(QUOTE_MIN_WAIT_MS + QUOTE_MAX_WAIT_MS);
	});

	it('forgets the oldest assets no card shows', () => {
		const quotes = new StockQuotes(fetcher({}).fetch);
		const shown = quotes.of({ symbol: 'A0', quotes: 'x' })!;
		const stop = quotes.watch(shown);
		const second = quotes.of({ symbol: 'A1', quotes: 'x' })!;
		for (let index = 2; index <= MAX_QUOTES_KEPT; index += 1) {
			quotes.of({ symbol: `A${index}`, quotes: 'x' });
		}
		// The one a card shows is kept; the oldest of the others made way.
		expect(quotes.of({ symbol: 'A0', quotes: 'x' })).toBe(shown);
		expect(quotes.of({ symbol: 'A1', quotes: 'x' })).not.toBe(second);
		stop();
	});
});
