// What a feed row's context menu (`PostMenu.svelte`) copies: the post's link and its text.

import type { FeedItem } from '#lib/api/types.ts';
import { httpUrl } from '#lib/sources/kit/link.ts';
import { payloadText, plainText } from '#lib/sources/kit/rich-text.ts';
import { payloadTranslation } from '#lib/sources/kit/translation.ts';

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

/**
 * What the context menu can copy of `item`: its link and its text (paragraphs apart). The text
 * is the one the post shows: its translation while it is `translated` and came with one
 * (a `translation` field, which stands in for a text and is nothing without one), else the
 * text as it was written.
 */
export function postCopy(item: FeedItem, translated = false): PostCopy {
	const payload = isRecord(item.payload) ? item.payload : {};
	let link: string | undefined;
	for (const key of LINK_KEYS) {
		link = httpUrl(payload[key]);
		if (link) break;
	}
	const written = payloadText(payload, TEXT_KEYS);
	const translation =
		translated && written.length > 0 ? payloadTranslation(payload)?.text : undefined;
	const text = (translation ?? written)
		.map((block) => plainText([block]))
		.join('\n\n')
		.trim();
	return link ? { link, text } : { text };
}

/**
 * The `data-id` of the feed row (`li[data-id]`) holding `target`, inside `list`; else `null`.
 * Also `null` on a link in the row (a mention, a hashtag, a person's name) and on a picture or
 * video (an avatar too, an emoji not): they keep the browser's own menu, which opens the one in a
 * new tab and copies or saves the other.
 */
export function rowIdAt(target: EventTarget | null, list: Element): number | null {
	if (!(target instanceof Element)) return null;
	const row = target.closest('li[data-id]');
	if (!row || !list.contains(row)) return null;
	const link = target.closest('a[href]');
	if (link && row.contains(link)) return null;
	if (target.matches('img:not([data-emoji]), video')) return null;
	const id = Number(row.getAttribute('data-id'));
	return Number.isFinite(id) ? id : null;
}
