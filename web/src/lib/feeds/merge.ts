// Pure helpers for ordering and merging feed items (newest first).

import type { FeedItem, JsonValue } from '#lib/api/types.ts';

/** Microseconds since the epoch for an RFC 3339 timestamp (keeps sub-ms precision). */
export function timestampMicros(iso: string): number {
	const ms = Date.parse(iso);
	const fraction = /\.(\d+)/.exec(iso)?.[1] ?? '';
	const subMillis = Number(`${fraction}000000`.slice(3, 6));
	return ms * 1000 + subMillis;
}

/**
 * `timestampMicros` of each item's `published_at`, parsed once per item: every merge sorts
 * the whole loaded list (up to 1000 items), and parsing dominated the comparisons.
 * Items are immutable (an update arrives as a new object), so the key never goes stale.
 */
const sortKeys = new WeakMap<FeedItem, number>();

function sortKey(item: FeedItem): number {
	let key = sortKeys.get(item);
	if (key === undefined) {
		key = timestampMicros(item.published_at);
		sortKeys.set(item, key);
	}
	return key;
}

/** Sort comparator matching the server: `published_at` desc, then `id` desc. */
export function compareItems(a: FeedItem, b: FeedItem): number {
	return sortKey(b) - sortKey(a) || b.id - a.id;
}

/** Whether two JSON values hold the same data (object keys in any order). */
export function sameJson(a: JsonValue, b: JsonValue): boolean {
	if (a === b) return true;
	if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return false;
	if (Array.isArray(a) || Array.isArray(b)) {
		if (!Array.isArray(a) || !Array.isArray(b) || a.length !== b.length) return false;
		return a.every((value, index) => sameJson(value, b[index]!));
	}
	const keys = Object.keys(a);
	if (keys.length !== Object.keys(b).length) return false;
	return keys.every((key) => Object.hasOwn(b, key) && sameJson(a[key]!, b[key]!));
}

/** Whether `a` and `b` are the same version of one item. */
function sameItem(a: FeedItem, b: FeedItem): boolean {
	return (
		a.id === b.id &&
		a.external_id === b.external_id &&
		a.published_at === b.published_at &&
		sameJson(a.payload, b.payload)
	);
}

/**
 * Merges `incoming` into `current` (sorted newest first) by id, sorted newest first. An
 * incoming item replaces the one held unless it is the same version of it: a reloaded page
 * mostly brings back what is shown, and a row whose item keeps its object does not render
 * again. When nothing is new or changed, `current` itself is returned.
 */
export function mergeItems(
	current: readonly FeedItem[],
	incoming: readonly FeedItem[]
): FeedItem[] {
	if (incoming.length === 0) return current as FeedItem[];
	const byId = new Map(current.map((item) => [item.id, item]));
	let changed = false;
	for (const item of incoming) {
		const held = byId.get(item.id);
		if (held && (held === item || sameItem(held, item))) continue;
		byId.set(item.id, item);
		changed = true;
	}
	return changed ? [...byId.values()].toSorted(compareItems) : (current as FeedItem[]);
}

/** Items at or newer than `boundary` (a loaded window that ends at `boundary`). */
export function newerOrEqual(items: readonly FeedItem[], boundary: FeedItem): FeedItem[] {
	return items.filter((item) => compareItems(item, boundary) <= 0);
}
