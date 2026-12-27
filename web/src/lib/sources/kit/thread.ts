// Threads: posts one author wrote one after another, each a reply to the last, which a feed
// shows as one post (`widgets/feed/FeedWidget.svelte`, `Post.svelte`). Pure, so it is
// unit-tested.

import type { FeedItem } from '#lib/api/types.ts';
import { httpUrl } from './link';

/**
 * Where a post stands in a thread: its first post (`start`), its last (`end`) or one between
 * them. A post in no thread has no place.
 */
export type ThreadPlace = 'start' | 'middle' | 'end';

/** Whether a post at `place` follows another of its thread: it shows no author of its own. */
export const continuesThread = (place: ThreadPlace | undefined): boolean =>
	place === 'middle' || place === 'end';

/** Whether a post at `place` is followed by another of its thread. */
export const threadGoesOn = (place: ThreadPlace | undefined): boolean =>
	place === 'start' || place === 'middle';

/** A feed's items as it shows them. */
export interface ThreadOrder {
	/**
	 * The items newest first, but each thread oldest first, as it is read. The objects are the
	 * ones given, so a row whose item is unchanged does not render again.
	 */
	items: readonly FeedItem[];
	/** The place of each post that is in a thread (or a group, `group.ts`), by item id. */
	places: ReadonlyMap<number, ThreadPlace>;
	/** How many items a group has, by the id of its first; none without groups. */
	counts?: ReadonlyMap<number, number>;
}

const NO_PLACES: ReadonlyMap<number, ThreadPlace> = new Map();

/** A feed's items as they are, for a source whose posts are never merged. */
export const unthreaded = (items: readonly FeedItem[]): ThreadOrder => ({
	items,
	places: NO_PLACES
});

/** What tells whether an item continues another, read from its payload. */
interface Link {
	/** The author's handle, without `@`, in lower case. */
	handle?: string;
	/** The author's profile. */
	profile?: string;
	/** The post's own page. */
	url?: string;
	/** The page of the post it replies to. */
	parent?: string;
	/** Whether it was reposted into the feed. */
	repost: boolean;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/**
 * Each item's `Link`, read once: every change of a feed goes through all it holds (up to 1000
 * items). Items are immutable (an update arrives as a new object), so none goes stale.
 */
const links = new WeakMap<FeedItem, Link>();

function linkOf(item: FeedItem): Link {
	let link = links.get(item);
	if (link) return link;
	const payload = isRecord(item.payload) ? item.payload : {};
	const author = isRecord(payload.author) ? payload.author : {};
	const handle =
		typeof author.handle === 'string'
			? author.handle.replace(/^\s*@/, '').trim().toLowerCase()
			: '';
	link = {
		handle: handle || undefined,
		profile: httpUrl(author.url),
		url: httpUrl(payload.url),
		parent: isRecord(payload.reply) ? httpUrl(payload.reply.url) : undefined,
		repost: isRecord(payload.repost)
	};
	links.set(item, link);
	return link;
}

/** Whether two posts have one author: by handle in any case, else by profile, never by name. */
function sameAuthor(a: Link, b: Link): boolean {
	if (a.handle && b.handle) return a.handle === b.handle;
	return !!a.profile && a.profile === b.profile;
}

/**
 * Whether `newer` continues `older` as a thread: it replies to that very post (its
 * `reply.url` is the other's `url`), both have the same author and neither was reposted into
 * the feed.
 */
export function continues(newer: FeedItem, older: FeedItem): boolean {
	const reply = linkOf(newer);
	if (!reply.parent || reply.repost) return false;
	const parent = linkOf(older);
	return !parent.repost && reply.parent === parent.url && sameAuthor(reply, parent);
}

/**
 * `items` (newest first) with their threads found. A thread is a run of items next to each
 * other of which each continues the one after it (`continues`): whatever else comes between
 * two posts ends it there, and what the author replies afterwards is a post of its own. A
 * thread is turned around, so that it reads from its first post down.
 */
export function threadOrder(items: readonly FeedItem[]): ThreadOrder {
	let ordered: FeedItem[] | undefined;
	let places: Map<number, ThreadPlace> | undefined;
	for (let first = 0; first < items.length; first++) {
		let last = first;
		while (last + 1 < items.length && continues(items[last]!, items[last + 1]!)) last++;
		if (last === first) {
			ordered?.push(items[first]!);
			continue;
		}
		// The first thread found: everything before it stands as it was.
		ordered ??= items.slice(0, first);
		places ??= new Map();
		for (let index = last; index >= first; index--) {
			const item = items[index]!;
			ordered.push(item);
			places.set(item.id, index === last ? 'start' : index === first ? 'end' : 'middle');
		}
		first = last;
	}
	return ordered && places ? { items: ordered, places } : unthreaded(items);
}
