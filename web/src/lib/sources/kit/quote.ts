// Validation of quoted posts (`QuotedPost.svelte`): a child post shown inside an item, or
// "Quoted post unavailable" in its place, and the post that one quotes in turn, shown inside it.
// Pure, so it is unit-tested.

import type {
	FeedMedia,
	FeedQuote,
	FeedQuoteKind,
	FeedQuoteUnavailable,
	JsonValue
} from '#lib/api/types.ts';
import { feedDisclosures, type ShownDisclosure } from './disclosure';
import { galleryMedia } from './gallery';
import { clamp } from './note';
import { isHttp } from './link';
import { feedUser, type ShownUser } from './post-context';
import { feedText, type ShownBlock } from './rich-text';
import { taggedPeople } from './tagged';
import { feedTranslation, type ShownTranslation } from './translation';

/** Longest quoted text shown; longer text is cut short. Mirrors `MAX_QUOTE_TEXT` in `server/src/sources/quote.rs`. */
export const MAX_QUOTE_TEXT = 1000;

/** Longest title shown; longer ones are cut short. Mirrors `MAX_QUOTE_TITLE` in `server/src/sources/quote.rs`. */
export const MAX_QUOTE_TITLE = 200;

/** A quoted post ready to show: an author, and a title, text or media. */
export interface ShownQuotedPost {
	kind: 'post';
	/** What it is when it is no post (the payload's `kind`): a broadcast, or an audio room. */
	form?: FeedQuoteKind;
	author: ShownUser;
	/** ISO 8601, when the date parses. */
	publishedAt?: string;
	/** A long-form post's (an article's), on one line; never empty. */
	title?: string;
	/** Plain or formatted (`feedText`); never empty. */
	text?: ShownBlock[];
	/** The text's translation (`feedTranslation`), cut like the text; none without a text. */
	translation?: ShownTranslation;
	/** Already checked (`galleryMedia`); may be empty when there is text. */
	media: FeedMedia[];
	/** The people tagged in its media (`taggedPeople`); never empty. */
	tagged?: ShownUser[];
	/** What is stated about it, such as "Made with AI" (`feedDisclosures`); never empty. */
	disclosures?: ShownDisclosure[];
	/** The post it quotes in turn, shown inside it. That one has none: quotes go no deeper. */
	quote?: ShownQuote;
	/** `http(s)` only. */
	url?: string;
}

/** A quoted post that cannot be shown, and why. */
export interface ShownUnavailableQuote {
	kind: 'unavailable';
	reason: FeedQuoteUnavailable;
	/** `http(s)` only. */
	url?: string;
}

/** What shows for an item's `quote`: the post, or "Quoted post unavailable". */
export type ShownQuote = ShownQuotedPost | ShownUnavailableQuote;

/** The translations `quote` shows: its text's, then that of the post it quotes in turn. */
export function quoteTranslations(quote: ShownQuote | undefined): ShownTranslation[] {
	if (!quote || quote.kind === 'unavailable') return [];
	return [...(quote.translation ? [quote.translation] : []), ...quoteTranslations(quote.quote)];
}

const REASONS: readonly FeedQuoteUnavailable[] = ['unknown', 'deleted', 'private', 'blocked'];

const FORMS: readonly FeedQuoteKind[] = ['broadcast', 'space'];

/** What a quoted post is called, by what it is: in its name, and on the button that opens it. */
export function quoteNouns(quote: Pick<ShownQuotedPost, 'form' | 'title'>): {
	name: string;
	open: string;
} {
	if (quote.form === 'broadcast') return { name: 'Broadcast', open: 'Open broadcast' };
	if (quote.form === 'space') return { name: 'Space', open: 'Open Space' };
	if (quote.title) return { name: 'Article', open: 'Open article' };
	return { name: 'Quoted post', open: 'Open quoted post' };
}

/** The line under "Quoted post unavailable" for each reason; none without one. */
export const UNAVAILABLE_REASON: Record<FeedQuoteUnavailable, string | undefined> = {
	unknown: undefined,
	deleted: 'Its author deleted it.',
	private: 'Its author shares posts only with approved followers.',
	blocked: 'A block between this account and its author hides it.'
};

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/**
 * What to show for a `FeedQuote`, or `undefined` for a value that is no quote (not an object).
 * Accepts anything. A quote marked `unavailable` (an unknown reason reads as `unknown`) is
 * unavailable, and so is one that cannot be shown: no author with a name or handle, or no title,
 * text or media that can be shown. A title is put on one line, trimmed and cut short. A date that does not parse and a link that is not `http(s)`
 * are dropped. Its `kind` (what it is when it is no post) is its `form`; an unknown one is
 * none. Its own `quote` (the post it quotes in turn) is read the same way, but whatever
 * that one quotes is left out. Its `translation` is that of its text, and is left out without one.
 */
export function feedQuote(value: JsonValue | FeedQuote | undefined): ShownQuote | undefined {
	return readQuote(value, true);
}

/** `feedQuote`, reading the quote's own quote only when `nesting`. */
function readQuote(value: unknown, nesting: boolean): ShownQuote | undefined {
	if (!isRecord(value)) return undefined;
	const urlText = typeof value.url === 'string' ? value.url.trim() : '';
	const url = urlText && isHttp(urlText) ? urlText : undefined;
	const unavailable = (reason: FeedQuoteUnavailable): ShownUnavailableQuote =>
		url ? { kind: 'unavailable', reason, url } : { kind: 'unavailable', reason };
	if (value.unavailable !== undefined && value.unavailable !== null) {
		return unavailable(REASONS.find((known) => known === value.unavailable) ?? 'unknown');
	}
	const author = feedUser(value.author);
	if (!author) return unavailable('unknown');
	const text = feedText(value.text as JsonValue, MAX_QUOTE_TEXT);
	const media = galleryMedia(value.media as JsonValue);
	const title =
		typeof value.title === 'string'
			? clamp(value.title.replace(/\s+/g, ' '), MAX_QUOTE_TITLE)
			: undefined;
	if (!title && text.length === 0 && media.length === 0) return unavailable('unknown');
	const quote: ShownQuotedPost = { kind: 'post', author, media };
	const form = FORMS.find((known) => known === value.kind);
	if (form) quote.form = form;
	if (title) quote.title = title;
	if (text.length > 0) {
		quote.text = text;
		const translation = feedTranslation(value.translation as JsonValue, MAX_QUOTE_TEXT);
		if (translation) quote.translation = translation;
	}
	if (typeof value.published_at === 'string' && !Number.isNaN(Date.parse(value.published_at))) {
		quote.publishedAt = value.published_at;
	}
	const tagged = taggedPeople(value.tagged as JsonValue);
	if (tagged.length > 0) quote.tagged = tagged;
	const disclosures = feedDisclosures(value.disclosures as JsonValue);
	if (disclosures.length > 0) quote.disclosures = disclosures;
	const inner = nesting ? readQuote(value.quote, false) : undefined;
	if (inner) quote.quote = inner;
	if (url) quote.url = url;
	return quote;
}

/**
 * Whether `a` and `b` are the same person: by handle (in any case) when both have one, else by
 * profile link when both have one. A name alone never matches.
 */
export function sameUser(a: ShownUser | undefined, b: ShownUser | undefined): boolean {
	if (!a || !b) return false;
	if (a.handle && b.handle) return a.handle.toLowerCase() === b.handle.toLowerCase();
	return !!a.url && a.url === b.url;
}

/** The quoted post of a payload: its `quote` field. */
export function payloadQuote(payload: unknown): ShownQuote | undefined {
	return isRecord(payload) ? feedQuote(payload.quote as JsonValue) : undefined;
}
