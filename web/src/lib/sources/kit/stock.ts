// Validation of stock cards (`StockCard.svelte`): a traded asset an item names, and what it
// trades at (a `StockQuote`, asked of the server when the card is shown). Pure, so it is
// unit-tested.

import type { FeedStock, JsonValue, StockQuote } from '#lib/api/types.ts';
import { isSafeImageUrl } from './gallery';
import { httpUrl } from './link';
import { clamp } from './note';

/** Longest symbol there is. Mirrors `MAX_STOCK_SYMBOL` in `server/src/sources/stock.rs`. */
export const MAX_STOCK_SYMBOL = 12;

/** Longest name shown; longer ones are cut short. Mirrors `MAX_STOCK_NAME` in `server/src/sources/stock.rs`. */
export const MAX_STOCK_NAME = 80;

/** The fewest prices that make a chart. */
export const MIN_CHART_POINTS = 2;

/** The most prices a chart is drawn from. Mirrors `MAX_STOCK_POINTS` in `server/src/sources/stock.rs`. */
export const MAX_CHART_POINTS = 500;

/** A stock card ready to show. */
export interface ShownStock {
	/** The ticker symbol, in capitals. */
	symbol: string;
	name?: string;
	/** `http(s)` only: the card is a link to it. */
	url?: string;
	/** The logo's address. */
	logo?: string;
	/** The server's resolver that tells the price (`/api/v1/stocks/<quotes>/<symbol>`). */
	quotes?: string;
}

/** Which way an asset went over the day. */
export type StockTone = 'up' | 'down' | 'flat';

/** What an asset trades at, ready to show. */
export interface ShownQuote {
	price?: number;
	/** An ISO 4217 code. */
	currency?: string;
	/** The change over the day, in percent. */
	change?: number;
	/** The day's prices, oldest first; empty, or enough for a chart. */
	points: number[];
	tone: StockTone;
	/** The logo's address, when it came with the price. */
	logo?: string;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

const SYMBOL = new RegExp(`^[A-Za-z0-9][A-Za-z0-9._]{0,${MAX_STOCK_SYMBOL - 1}}$`);
/** A resolver's name, as the server registers them. */
const RESOLVER = /^[a-z][a-z0-9_-]{0,63}$/;
const CURRENCY = /^[A-Z]{3}$/;

/** `value` as a ticker symbol is written, in capitals, or `undefined` when it can be none. */
export function stockSymbol(value: unknown): string | undefined {
	return typeof value === 'string' && SYMBOL.test(value) ? value.toUpperCase() : undefined;
}

/** The address of a logo (a `FeedImage`) that can be shown, or `undefined`. */
function logoUrl(value: unknown): string | undefined {
	if (!isRecord(value) || typeof value.url !== 'string') return undefined;
	const url = value.url.trim();
	return url && isSafeImageUrl(url) ? url : undefined;
}

/**
 * A `FeedStock` that can be shown, or `undefined`. Accepts anything: one without a ticker
 * symbol is none. The name is put on one line and cut short; an unsafe link or logo and a
 * resolver's name that can be none are dropped.
 */
export function feedStock(value: JsonValue | FeedStock | undefined): ShownStock | undefined {
	if (!isRecord(value)) return undefined;
	const symbol = stockSymbol(value.symbol);
	if (!symbol) return undefined;
	const stock: ShownStock = { symbol };
	const name =
		typeof value.name === 'string'
			? clamp(value.name.replace(/\s+/g, ' '), MAX_STOCK_NAME)
			: undefined;
	if (name) stock.name = name;
	const url = httpUrl(value.url);
	if (url) stock.url = url;
	const logo = logoUrl(value.logo);
	if (logo) stock.logo = logo;
	if (typeof value.quotes === 'string' && RESOLVER.test(value.quotes)) stock.quotes = value.quotes;
	return stock;
}

/** The stock card of a payload: its `stock` field. */
export function payloadStock(payload: unknown): ShownStock | undefined {
	return isRecord(payload) ? feedStock(payload.stock as JsonValue) : undefined;
}

/** The path the server tells what `stock` trades at, or `undefined` when nothing does. */
export function quotePath(stock: Pick<ShownStock, 'symbol' | 'quotes'>): string | undefined {
	return stock.quotes ? `/stocks/${stock.quotes}/${encodeURIComponent(stock.symbol)}` : undefined;
}

const amount = (value: unknown): number | undefined =>
	typeof value === 'number' && Number.isFinite(value) && value > 0 ? value : undefined;

/**
 * A `StockQuote` that can be shown, or `undefined` when it tells nothing. Accepts anything: a
 * price and the chart's prices are finite and above zero, a change finite; fewer prices than
 * make a chart are none. Which way the day went is the change's sign, else the chart's ends.
 */
export function stockQuote(value: JsonValue | StockQuote | undefined): ShownQuote | undefined {
	if (!isRecord(value)) return undefined;
	const price = amount(value.price);
	const change =
		typeof value.change_percent === 'number' && Number.isFinite(value.change_percent)
			? value.change_percent
			: undefined;
	const told = Array.isArray(value.points) ? value.points : [];
	let points = told.flatMap((point) => amount(point) ?? []);
	if (points.length > MAX_CHART_POINTS) points = points.slice(-MAX_CHART_POINTS);
	if (points.length < MIN_CHART_POINTS) points = [];
	const logo = logoUrl(value.logo);
	if (price === undefined && change === undefined && points.length === 0 && !logo) {
		return undefined;
	}
	const moved = change ?? (points.length > 0 ? points[points.length - 1]! - points[0]! : 0);
	const quote: ShownQuote = {
		points,
		tone: moved > 0 ? 'up' : moved < 0 ? 'down' : 'flat'
	};
	if (price !== undefined) quote.price = price;
	if (change !== undefined) quote.change = change;
	if (typeof value.currency === 'string' && CURRENCY.test(value.currency)) {
		quote.currency = value.currency;
	}
	if (logo) quote.logo = logo;
	return quote;
}

// Formatters are built once (see `time.svelte.ts`): one a currency and kind of price.
const prices = new Map<string, Intl.NumberFormat>();

function priceFormat(currency: string | undefined, small: boolean): Intl.NumberFormat {
	const key = `${currency ?? ''}|${small}`;
	let format = prices.get(key);
	if (!format) {
		// A price under 1 keeps the digits that tell it: $0.0421, not $0.04.
		const digits: Intl.NumberFormatOptions = small
			? { minimumSignificantDigits: 2, maximumSignificantDigits: 4 }
			: { minimumFractionDigits: 2, maximumFractionDigits: 2 };
		try {
			format = new Intl.NumberFormat(
				undefined,
				currency ? { style: 'currency', currency, ...digits } : digits
			);
		} catch {
			// A code the browser takes for no currency.
			format = new Intl.NumberFormat(undefined, digits);
		}
		prices.set(key, format);
	}
	return format;
}

/** A price as text: "$150.35", "$0.0421", or the number alone without a currency. */
export function formatPrice(price: number, currency?: string): string {
	return priceFormat(currency, price < 1).format(price);
}

const changes = new Intl.NumberFormat(undefined, {
	style: 'percent',
	signDisplay: 'exceptZero',
	minimumFractionDigits: 2,
	maximumFractionDigits: 2
});

/** A change in percent as text, always with its sign: "+1.24%", "-0.94%", "0.00%". */
export function formatChange(percent: number): string {
	return changes.format(percent / 100);
}

/** What stands in for a logo: the symbol's first character. */
export function stockInitial(symbol: string): string {
	return symbol.charAt(0);
}
