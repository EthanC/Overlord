// Validation of poll results (`PollResults.svelte`): the options of a poll in an item, each with
// its share of the votes and its picture, the total and when voting ends. Pure, so it is
// unit-tested.

import type { FeedMedia, FeedPoll, JsonValue } from '#lib/api/types.ts';
import { formatNumber, formatRelative } from '#lib/time.svelte.ts';
import { galleryMedia } from './gallery';
import { clamp } from './note';

/** Most options shown; the rest are dropped. Mirrors `MAX_POLL_OPTIONS` in `server/src/sources/poll.rs`. */
export const MAX_POLL_OPTIONS = 10;

/** Longest option label shown. Mirrors `MAX_POLL_LABEL` in `server/src/sources/poll.rs`. */
export const MAX_POLL_LABEL = 100;

/** Longest emoji shown, in characters (code points): room for a ZWJ sequence with skin tones. */
export const MAX_POLL_EMOJI = 16;

/** One option of a poll, ready to show. */
export interface ShownPollOption {
	/** Its label, "Option N" without a label or emoji. */
	label?: string;
	emoji?: string;
	/** Its votes, when the poll gives them. */
	votes?: number;
	/** Its share of the votes, 0 to 1 (`share` below), when it has votes. */
	share?: number;
	/** Its share as a whole percentage. */
	percent?: number;
	/** Whether it has the most votes (more than none); ties all lead. */
	leading: boolean;
	/** Where its picture is in the poll's `images`, when it has one that can be shown. */
	imageIndex?: number;
}

/** A poll ready to show: at least one option. */
export interface ShownPoll {
	options: ShownPollOption[];
	/**
	 * The options' pictures, in the options' order, as the media viewer takes them: a click on
	 * one opens them all. Each is described by its own `alt`, else by its option's label (or
	 * emoji). Absent when no option has a picture.
	 */
	images?: FeedMedia[];
	/** How many people voted, as the poll gives it. */
	total?: number;
	/** When voting ends or ended, an ISO date. */
	endsAt?: string;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/** `value` on one line (runs of whitespace as one space), trimmed and cut to `max` characters. */
const line = (value: unknown, max: number) =>
	typeof value === 'string' ? clamp(value.replace(/\s+/g, ' '), max) : undefined;

/** A count: a non-negative finite number, rounded down. */
const count = (value: unknown) =>
	typeof value === 'number' && Number.isFinite(value) && value >= 0 ? Math.floor(value) : undefined;

/**
 * An option's picture (a `FeedImage`) that can be shown, or `undefined`: an image whatever the
 * entry says it is, with a safe URL. Without a description of its own it gets `name`, the
 * option's.
 */
function optionImage(value: unknown, name: string): FeedMedia | undefined {
	if (!isRecord(value)) return undefined;
	// A poll's pictures are never blurred, as thumbnails or in the viewer: `explicit` is a
	// gallery's.
	const [image] = galleryMedia([{ ...value, type: 'image', explicit: false }] as JsonValue[]);
	if (!image) return undefined;
	return image.alt ? image : { ...image, alt: name };
}

/**
 * What the options' shares are of: `total` (the voters) when it is at least each option's votes,
 * so in a poll with several choices per voter the shares may add up to more than 100%; else the
 * options' votes added up.
 */
function base(votes: (number | undefined)[], total: number | undefined): number {
	const counted = votes.filter((value) => value !== undefined);
	const most = Math.max(0, ...counted);
	if (total !== undefined && total > 0 && total >= most) return total;
	return counted.reduce((sum, value) => sum + value, 0);
}

/**
 * A `FeedPoll` that can be shown, or `undefined`. Accepts anything: a poll without an `options`
 * array holding an object is none. Options past `MAX_POLL_OPTIONS` are dropped, labels put on one
 * line and cut short, and invalid counts, end times or pictures ignored.
 */
export function feedPoll(value: JsonValue | FeedPoll | undefined): ShownPoll | undefined {
	if (!isRecord(value) || !Array.isArray(value.options)) return undefined;
	const entries = (value.options as unknown[])
		.filter(isRecord)
		.slice(0, MAX_POLL_OPTIONS)
		.map((option, index) => {
			const emoji = line(option.emoji, MAX_POLL_EMOJI);
			const label =
				line(option.label, MAX_POLL_LABEL) ?? (emoji ? undefined : `Option ${index + 1}`);
			return {
				label,
				emoji,
				votes: count(option.votes),
				image: optionImage(option.image, label ?? emoji ?? '')
			};
		});
	if (entries.length === 0) return undefined;

	const total = count(value.total_votes);
	const of = base(
		entries.map((entry) => entry.votes),
		total
	);
	const most = Math.max(0, ...entries.map((entry) => entry.votes ?? 0));
	const images: FeedMedia[] = [];
	const options = entries.map(({ label, emoji, votes, image }): ShownPollOption => {
		const option: ShownPollOption = { leading: most > 0 && votes === most };
		if (label) option.label = label;
		if (emoji) option.emoji = emoji;
		if (votes !== undefined) {
			const share = of > 0 ? Math.min(1, votes / of) : 0;
			Object.assign(option, { votes, share, percent: Math.round(share * 100) });
		}
		if (image) option.imageIndex = images.push(image) - 1;
		return option;
	});

	const poll: ShownPoll = { options };
	if (images.length > 0) poll.images = images;
	if (total !== undefined) poll.total = total;
	const endsAt = typeof value.ends_at === 'string' ? value.ends_at : undefined;
	if (endsAt && Number.isFinite(Date.parse(endsAt))) poll.endsAt = endsAt;
	return poll;
}

/** The poll of a payload: its `poll` field. */
export function payloadPoll(payload: unknown): ShownPoll | undefined {
	return isRecord(payload) ? feedPoll(payload.poll as JsonValue) : undefined;
}

/** Whether voting has ended at `now`, and saying when it ends or ended: "Ends in 3 hours". */
export function pollTiming(endsAt: string, now: number): { ended: boolean; text: string } {
	const left = Date.parse(endsAt) - now;
	const ended = left <= 0;
	if (Math.abs(left) < 60_000) {
		return { ended, text: ended ? 'Just ended' : 'Ends in less than a minute' };
	}
	const when = formatRelative(endsAt, now);
	return { ended, text: ended ? `Ended ${when}` : `Ends ${when}` };
}

/** What `votes` of them are called: "vote" for one, else "votes". */
export function votesNoun(votes: number): string {
	return votes === 1 ? 'vote' : 'votes';
}

/** "1 vote", "1,234 votes". */
export function formatVotes(votes: number): string {
	return `${formatNumber(votes)} ${votesNoun(votes)}`;
}
