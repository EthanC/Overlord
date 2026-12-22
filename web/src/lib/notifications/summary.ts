// What a desktop notification says about the items that arrived in a feed.

import type { FeedItem, JsonValue } from '#lib/api/types.ts';
import { payloadMedia } from '#lib/sources/kit/gallery.ts';
import { httpUrl } from '#lib/sources/kit/link.ts';
import { feedUser } from '#lib/sources/kit/post-context.ts';
import { payloadText, plainText } from '#lib/sources/kit/rich-text.ts';

/** Longest notification body, in characters (systems cut theirs shorter still). */
export const MAX_BODY = 200;

/** Overlord's own icon (`web/static`), for a notification whose author has no picture. */
export const APP_ICON = '/app-icon-192.png';

export interface ArrivalSummary {
	/** `notificationTitle`'s. */
	title: string;
	body: string;
	/**
	 * The newest item's author's avatar, when it is `http(s)` (systems show no `data:` SVG);
	 * else `APP_ICON`.
	 */
	icon: string;
}

const TEXT_KEYS = ['body', 'text', 'content', 'summary', 'description', 'title', 'name'];

const isRecord = (value: unknown): value is Record<string, JsonValue> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/** Separates the parts of a notification's title, as in the page's title. */
const TITLE_SEPARATOR = ' · ';

/**
 * A notification's title: "Dashboard · Widget", naming where the items arrived.
 * Empty names are left out.
 */
export function notificationTitle(dashboardName: string | undefined, widgetTitle: string): string {
	return [dashboardName, widgetTitle]
		.map((part) => part?.trim())
		.filter(Boolean)
		.join(TITLE_SEPARATOR);
}

/** One line about `item`: its author (if any) and its text, else what it carries. */
export function itemLine(item: FeedItem): string {
	const payload = isRecord(item.payload) ? item.payload : {};
	const author = feedUser(payload.author);
	const text = plainText(payloadText(payload, TEXT_KEYS)).replace(/\s+/g, ' ').trim();
	const what = text || (payloadMedia(payload).length > 0 ? 'Shared media' : 'New item');
	return author ? `${author.name}: ${what}` : what;
}

/** Cuts `text` to `max` characters, the last one an ellipsis. */
function clip(text: string, max: number): string {
	const chars = [...text];
	return chars.length <= max ? text : `${chars.slice(0, max - 1).join('')}…`;
}

/**
 * The notification for `items` (newest first) arriving where `title` names (`notificationTitle`):
 * the newest item's line, under a count when several arrived together.
 */
export function arrivalSummary(title: string, items: readonly FeedItem[]): ArrivalSummary {
	const newest = items[0];
	const line = newest ? itemLine(newest) : 'New item';
	const body = items.length > 1 ? `${items.length} new items\n${line}` : line;
	const payload = newest && isRecord(newest.payload) ? newest.payload : {};
	const author = isRecord(payload.author) ? payload.author : {};
	return { title, body: clip(body, MAX_BODY), icon: httpUrl(author.avatar) ?? APP_ICON };
}
