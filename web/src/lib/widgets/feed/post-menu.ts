// What a feed row's context menu (`PostMenu.svelte`) copies: the post's link and its text.

import type { FeedItem } from '#lib/api/types.ts';
import { httpUrl } from '#lib/sources/kit/link.ts';
import { payloadText, plainText } from '#lib/sources/kit/rich-text.ts';

/** Fields that may hold a post's page, as `GenericItem` reads them. */
const LINK_KEYS = ['url', 'link', 'href'];
/** Fields that may hold a post's text (plain or a `FeedText`), as `GenericItem` reads them. */
const TEXT_KEYS = ['body', 'text', 'content', 'summary', 'description'];

export interface PostCopy {
	/** The post's `http(s)` link, if it has one. */
	link?: string;
	/** The post's text without its formatting; empty without text. */
	text: string;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/** What the context menu can copy of `item`: its link and its text (paragraphs apart). */
export function postCopy(item: FeedItem): PostCopy {
	const payload = isRecord(item.payload) ? item.payload : {};
	let link: string | undefined;
	for (const key of LINK_KEYS) {
		link = httpUrl(payload[key]);
		if (link) break;
	}
	const text = payloadText(payload, TEXT_KEYS)
		.map((block) => plainText([block]))
		.join('\n\n')
		.trim();
	return link ? { link, text } : { text };
}

/** The `data-id` of the feed row (`li[data-id]`) holding `target`, inside `list`; else `null`. */
export function rowIdAt(target: EventTarget | null, list: Element): number | null {
	if (!(target instanceof Element)) return null;
	const row = target.closest('li[data-id]');
	if (!row || !list.contains(row)) return null;
	const id = Number(row.getAttribute('data-id'));
	return Number.isFinite(id) ? id : null;
}
