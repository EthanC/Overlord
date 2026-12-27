// Validation and wording of the context lines above posts (`PostContext.svelte`): "Replying
// to Ada Byte" (a `FeedReply`), "Reposted by Grace Loop" (a `FeedRepost`) and, in GitHub's
// activity, "Forked from engines/loom" (`github/activity.ts`). Pure, so it is unit-tested.

import type { FeedReply, FeedRepost, JsonValue } from '#lib/api/types.ts';
import { feedBadges, type ShownBadge } from './badge';
import { isSafeImageUrl } from './gallery';
import { isHttp } from './link';
import { clamp } from './note';

/** Most avatars shown; the others are only counted. */
export const MAX_CONTEXT_AVATARS = 3;

/** Most people read from a line, to bound the work on odd payloads. */
const MAX_PEOPLE = 100;

/** Longest name or handle shown. */
const MAX_NAME = 64;

/** What a line says about its post. A `fork`'s names a repository where the others name people. */
export type PostContextKind = 'reply' | 'repost' | 'fork';

/** The words before the first person's name. */
export const CONTEXT_LEAD: Record<PostContextKind, string> = {
	reply: 'Replying to',
	repost: 'Reposted by',
	fork: 'Forked from'
};

/** The name of the button at the end of a line that opens its link. */
export const CONTEXT_LINK_LABEL: Record<PostContextKind, string> = {
	reply: 'Open parent post',
	repost: 'Open repost',
	fork: 'Open original repository'
};

/** Someone a line names, ready to show. */
export interface ShownUser {
	/** Their display name; their handle when they are `nameless`. */
	name: string;
	/**
	 * Set when only their handle is known. A `name` equal to the handle does not say so: many
	 * people's display name is their handle.
	 */
	nameless?: true;
	/** Without the `@`. */
	handle?: string;
	avatar?: string;
	/** Background hue (0-359) of the initials. */
	hue: number;
	/** Their profile, `http(s)` only. */
	url?: string;
	/** Shown after their name where they show as an author (`feedBadges`); absent when none. */
	badges?: ShownBadge[];
}

/** A line ready to show: at least one person, and its link if it is safe. */
export interface ShownPostContext {
	kind: PostContextKind;
	people: [ShownUser, ...ShownUser[]];
	url?: string;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/** A stable hue (0-359) for `text`, for people whose source gives none. */
export function hueFor(text: string): number {
	let hash = 0;
	for (const char of text) hash = (hash * 31 + char.codePointAt(0)!) % 360;
	return hash;
}

/**
 * Someone named in a payload (a `FeedUser`), ready to show, or `undefined` without a name or
 * handle. An avatar URL that is not safe and a profile link that is not `http(s)` are dropped; a
 * missing hue is derived from the handle. Badges are read with `feedBadges`.
 */
export function feedUser(value: unknown): ShownUser | undefined {
	if (!isRecord(value)) return undefined;
	const name = clamp(value.name, MAX_NAME);
	const handle = clamp(
		typeof value.handle === 'string' ? value.handle.replace(/^\s*@/, '') : undefined,
		MAX_NAME
	);
	if (!name && !handle) return undefined;
	const hue =
		typeof value.avatar_hue === 'number' && Number.isInteger(value.avatar_hue)
			? ((value.avatar_hue % 360) + 360) % 360
			: hueFor(handle ?? name!);
	const user: ShownUser = { name: name ?? handle!, hue };
	if (!name) user.nameless = true;
	if (handle) user.handle = handle;
	const avatar = typeof value.avatar === 'string' ? value.avatar.trim() : '';
	if (avatar && isSafeImageUrl(avatar)) user.avatar = avatar;
	const url = typeof value.url === 'string' ? value.url.trim() : '';
	if (url && isHttp(url)) user.url = url;
	const badges = feedBadges(value.badges);
	if (badges.length > 0) user.badges = badges;
	return user;
}

/**
 * The line of `kind` read from `value`'s `field` of people, or `undefined`. Accepts anything:
 * people without a name or handle are skipped, and a line with nobody left is none. A link
 * that is not `http(s)` is dropped.
 */
function postContext(
	kind: PostContextKind,
	value: unknown,
	field: 'to' | 'by'
): ShownPostContext | undefined {
	if (!isRecord(value)) return undefined;
	const list = value[field];
	if (!Array.isArray(list)) return undefined;
	const people = list
		.slice(0, MAX_PEOPLE)
		.map(feedUser)
		.filter((user) => user !== undefined);
	if (people.length === 0) return undefined;
	const context: ShownPostContext = { kind, people: people as ShownPostContext['people'] };
	const url = typeof value.url === 'string' ? value.url.trim() : '';
	if (url && isHttp(url)) context.url = url;
	return context;
}

/** "Replying to …" from a `FeedReply`, or `undefined`. */
export const feedReply = (value: JsonValue | FeedReply | undefined) =>
	postContext('reply', value, 'to');

/** "Reposted by …" from a `FeedRepost`, or `undefined`. */
export const feedRepost = (value: JsonValue | FeedRepost | undefined) =>
	postContext('repost', value, 'by');

/** The lines above a post, from its payload's `repost` and `reply` fields, in that order. */
export function postContexts(payload: unknown): ShownPostContext[] {
	if (!isRecord(payload)) return [];
	return [feedRepost(payload.repost as JsonValue), feedReply(payload.reply as JsonValue)].filter(
		(context) => context !== undefined
	);
}

/** How a person is named in the line: their name, else (with only a handle) `@handle`. */
export const contextTarget = (user: ShownUser): string =>
	user.nameless ? `@${user.name}` : user.name;

/** "and 2 others" for everyone after the first; empty for a line naming one person. */
export function contextOthers(context: ShownPostContext): string {
	const others = context.people.length - 1;
	if (others === 0) return '';
	return `and ${others} ${others === 1 ? 'other' : 'others'}`;
}
