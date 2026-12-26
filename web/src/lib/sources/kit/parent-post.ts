// Validation of the posts that replies are to, as their preview shows them (`PostPreview.svelte`):
// a `FeedPost`, asked of the server when a card opens. Pure, so it is unit-tested.

import type { FeedMedia, FeedPost, JsonValue } from '#lib/api/types.ts';
import { galleryMedia } from './gallery';
import { httpUrl } from './link';
import { feedPoll, type ShownPoll } from './poll';
import { feedUser, type ShownUser } from './post-context';
import { RESOLVER } from './profile';
import { MAX_QUOTE_TEXT } from './quote';
import { feedText, type ShownBlock } from './rich-text';
import { feedTranslation, type ShownTranslation } from './translation';

/** Longest link asked about, in bytes. Mirrors `MAX_POST_URL` in `server/src/sources/parent.rs`. */
export const MAX_POST_URL = 512;

/** A post ready to show by itself. */
export interface ShownParentPost {
	author: ShownUser;
	/** ISO 8601, when the date parses. */
	publishedAt?: string;
	/** Plain or formatted (`feedText`), cut like a quoted post's; empty without one. */
	body: ShownBlock[];
	/** The body's translation, cut like it; none for a post without a body. */
	translation?: ShownTranslation;
	/** Already checked (`galleryMedia`). */
	media: FeedMedia[];
	poll?: ShownPoll;
	/** `http(s)` only. */
	url?: string;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/**
 * The path the server tells the post at `url` at (`/posts/<resolver>?url=`), or `undefined`
 * when no resolver does or there is no link to ask by. With `translate`, its translation is
 * wanted, which the server may have to ask upstream for.
 */
export function postPath(
	resolver: string | undefined,
	url: string | undefined,
	translate = false
): string | undefined {
	if (!resolver || !RESOLVER.test(resolver)) return undefined;
	if (!url || new TextEncoder().encode(url).length > MAX_POST_URL) return undefined;
	const path = `/posts/${resolver}?url=${encodeURIComponent(url)}`;
	return translate ? `${path}&translate=true` : path;
}

/**
 * A `FeedPost` that can be shown, or `undefined` without an author who can be named
 * (`feedUser`). Accepts anything: each part is read by its part of the kit, which drops what is
 * malformed or unsafe. A post may show nothing but its author (`isBare`).
 */
export function feedPost(value: JsonValue | FeedPost | undefined): ShownParentPost | undefined {
	if (!isRecord(value)) return undefined;
	const author = feedUser(value.author);
	if (!author) return undefined;
	const post: ShownParentPost = {
		author,
		body: feedText(value.body as JsonValue, MAX_QUOTE_TEXT),
		media: galleryMedia(value.media as JsonValue)
	};
	if (typeof value.published_at === 'string' && Number.isFinite(Date.parse(value.published_at))) {
		post.publishedAt = value.published_at;
	}
	if (post.body.length > 0) {
		const translation = feedTranslation(value.translation as JsonValue, MAX_QUOTE_TEXT);
		if (translation) post.translation = translation;
	}
	const poll = feedPoll(value.poll as JsonValue);
	if (poll) post.poll = poll;
	const url = httpUrl(value.url);
	if (url) post.url = url;
	return post;
}

/** Whether `post` has nothing to show below its author: a repost of a link, a card alone. */
export const isBare = ({ body, media, poll }: ShownParentPost): boolean =>
	body.length === 0 && media.length === 0 && !poll;
