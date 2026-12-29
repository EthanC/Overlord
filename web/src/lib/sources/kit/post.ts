// What a post shows (`Post.svelte`), read from its payload's fields. Pure, so it is unit-tested.

import type {
	FeedDisclosure,
	FeedLinkPreview,
	FeedMedia,
	FeedNote,
	FeedPoll,
	FeedQuote,
	FeedReply,
	FeedRepost,
	FeedStock,
	FeedText,
	FeedTranslation,
	FeedUser
} from '#lib/api/types.ts';
import type { IconComponent } from '#lib/widgets/types.ts';
import { feedDisclosures, type ShownDisclosure } from './disclosure';
import { galleryMedia } from './gallery';
import { httpUrl } from './link';
import { feedLinkPreview, type ShownLinkPreview } from './link-preview';
import { feedNote, type ShownNote } from './note';
import type { ShownAnimation } from './metric-animation';
import { feedPoll, type ShownPoll } from './poll';
import { feedUser, postContexts, type ShownPostContext, type ShownUser } from './post-context';
import { feedQuote, quoteTranslations, type ShownQuote } from './quote';
import { feedText, type ShownBlock } from './rich-text';
import { feedStock, type ShownStock } from './stock';
import { taggedPeople } from './tagged';
import { feedTranslation, type ShownTranslation } from './translation';

/**
 * The fields of a payload that a post shows, under the names the kit's types have in the
 * payloads of the server's sources (`server/src/sources/`). A payload with these fields is one
 * as it is: `<Post post={payload} />`. Only the author is required; a source's own author type
 * does if it has a `FeedUser`'s fields.
 */
export interface PostFields {
	author: FeedUser;
	/** The post's page: the post (outside its links and controls) and its timestamp open it. */
	url?: string;
	/** The page of the post's versions, on a post that was edited: a pencil links to it. */
	edit_history?: string;
	/** Whether the post was deleted at its source since it was read. */
	deleted?: boolean;
	repost?: FeedRepost;
	reply?: FeedReply;
	body?: FeedText;
	/** The `body` in another language, as the source's upstream translated it. */
	translation?: FeedTranslation;
	media?: FeedMedia[];
	/** The people tagged in the `media`. */
	tagged?: FeedUser[];
	/** What is stated about the post, such as "Made with AI". */
	disclosures?: FeedDisclosure[];
	poll?: FeedPoll;
	/** The asset the post names, shown as a stock card. */
	stock?: FeedStock;
	link_preview?: FeedLinkPreview;
	quote?: FeedQuote;
	note?: FeedNote;
}

/** A count in the row below a post. */
export interface PostMetric {
	icon: IconComponent;
	value: number;
	/** What is counted, in the plural: "replies". */
	label: string;
	/** The same for a count of one: "reply". */
	singular: string;
	/**
	 * Left out where the post is too narrow for all of its metrics: the `first` to go under
	 * 18rem, the `second` under 14rem. A row with such a metric also closes up under 18rem.
	 */
	drop?: 'first' | 'second';
	/**
	 * What the count plays over its icon (`feedAnimation`): when the post is first seen, when the
	 * count changes and when it is pointed at.
	 */
	animation?: ShownAnimation;
}

/** A post ready to show: every part checked, and absent (or empty) when it has nothing safe. */
export interface ShownPost {
	author: ShownUser;
	/** `http(s)` only. */
	url?: string;
	/** The post's versions, on a post that was edited; `http(s)` only. */
	editHistory?: string;
	/** Whether the post was deleted at its source: it has a red border and a trash can. */
	deleted: boolean;
	/** "Reposted by …", then "Replying to …". */
	contexts: ShownPostContext[];
	body: ShownBlock[];
	/** The body's translation; none for a post without a body. */
	translation?: ShownTranslation;
	media: FeedMedia[];
	/** The people tagged in the media. */
	tagged: ShownUser[];
	disclosures: ShownDisclosure[];
	poll?: ShownPoll;
	stock?: ShownStock;
	linkPreview?: ShownLinkPreview;
	quote?: ShownQuote;
	note?: ShownNote;
}

/**
 * The translations `post` came with: its own text's, then its quoted posts'. A post with one
 * has a button that switches it between its translations and its texts as written.
 */
export function postTranslations(
	post: Pick<ShownPost, 'translation' | 'quote'>
): ShownTranslation[] {
	return [...(post.translation ? [post.translation] : []), ...quoteTranslations(post.quote)];
}

/** The author of a post whose payload gives neither a name nor a handle. */
export const UNKNOWN_AUTHOR: ShownUser = { name: 'Unknown', hue: 220 };

/**
 * What `post` shows. Accepts anything a payload may hold: each field is read by its part of
 * the kit, which drops what is malformed or unsafe.
 */
export function shownPost(post: PostFields): ShownPost {
	const body = feedText(post.body);
	return {
		author: feedUser(post.author) ?? UNKNOWN_AUTHOR,
		url: httpUrl(post.url),
		editHistory: httpUrl(post.edit_history),
		deleted: post.deleted === true,
		contexts: postContexts(post),
		body,
		// A translation stands in for a text: without one it has no place.
		translation: body.length > 0 ? feedTranslation(post.translation) : undefined,
		media: galleryMedia(post.media),
		tagged: taggedPeople(post.tagged),
		disclosures: feedDisclosures(post.disclosures),
		poll: feedPoll(post.poll),
		stock: feedStock(post.stock),
		linkPreview: feedLinkPreview(post.link_preview),
		quote: feedQuote(post.quote),
		note: feedNote(post.note)
	};
}
