// Validation of the profiles people's names preview (`ProfilePreview.svelte`): a `FeedProfile`,
// asked of the server when a card opens. Pure, so it is unit-tested.

import type { FeedProfile, JsonValue } from '#lib/api/types.ts';
import type { ShownBadge } from './badge';
import { isSafeImageUrl } from './gallery';
import { httpUrl } from './link';
import { feedUser, hueFor, type ShownUser } from './post-context';
import { feedLine, feedText, type ShownBlock, type ShownSpan } from './rich-text';

/** Longest handle asked about. Mirrors `MAX_HANDLE` in `server/src/sources/profile.rs`. */
export const MAX_HANDLE = 64;

/** Longest bio shown, in characters; longer ones are cut short. */
export const MAX_BIO = 500;

/** Longest location shown; longer ones are cut short. */
export const MAX_LOCATION = 100;

/** A profile ready to show. */
export interface ShownProfile {
	user: ShownUser;
	/** The address of the picture across the top. */
	banner?: string;
	/** What the person says of themselves (`feedText`); empty when nothing. */
	bio: ShownBlock[];
	/** Where they say they are: one line (`feedLine`). */
	location?: ShownSpan[];
	/** When the account was made: a date the browser can read. */
	joinedAt?: string;
	following?: number;
	followers?: number;
	/** Links to the pages that list them (`httpUrl`). */
	followingUrl?: string;
	followersUrl?: string;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/** What the server takes for a handle (`profile_handle` in `server/src/sources/profile.rs`). */
const HANDLE = new RegExp(`^[A-Za-z0-9_][A-Za-z0-9_.-]{0,${MAX_HANDLE - 1}}$`);
/** A resolver's name, as the server registers them. */
export const RESOLVER = /^[a-z][a-z0-9_-]{0,63}$/;

/**
 * The path the server tells `handle`'s profile at (`/profiles/<resolver>/<handle>`), or
 * `undefined` when no resolver does or the handle can be none. The same for a handle in any
 * case, as handles are.
 */
export function profilePath(
	resolver: string | undefined,
	handle: string | undefined
): string | undefined {
	if (!resolver || !RESOLVER.test(resolver)) return undefined;
	if (!handle || !HANDLE.test(handle)) return undefined;
	return `/profiles/${resolver}/${handle.toLowerCase()}`;
}

/** What is known of someone `span` mentions: their handle and its link. None for another span. */
export function mentionedUser(span: Pick<ShownSpan, 'mention' | 'link'>): ShownUser | undefined {
	const { mention: handle, link: url } = span;
	return handle ? { name: handle, nameless: true, handle, hue: hueFor(handle), url } : undefined;
}

/** What is known of the account `badge` stands for (an organization). None for another badge. */
export function badgeUser(badge: ShownBadge): ShownUser | undefined {
	const { handle, label, image, url } = badge;
	return handle ? { name: label, handle, hue: hueFor(handle), avatar: image, url } : undefined;
}

const count = (value: unknown): number | undefined =>
	typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 ? value : undefined;

/**
 * A `FeedProfile` that can be shown, or `undefined` without a person who can be named
 * (`feedUser`). Accepts anything: an unsafe banner or link, a date that is none and a count that is no
 * whole number are dropped; the location is put on one line, and it and the bio are cut short.
 */
export function feedProfile(value: JsonValue | FeedProfile | undefined): ShownProfile | undefined {
	if (!isRecord(value)) return undefined;
	const user = feedUser(value.user);
	if (!user) return undefined;
	const profile: ShownProfile = { user, bio: feedText(value.bio as JsonValue, MAX_BIO) };
	const banner =
		isRecord(value.banner) && typeof value.banner.url === 'string' ? value.banner.url.trim() : '';
	if (banner && isSafeImageUrl(banner)) profile.banner = banner;
	const location = feedLine(value.location as JsonValue, MAX_LOCATION);
	if (location) profile.location = location;
	if (typeof value.joined_at === 'string' && Number.isFinite(Date.parse(value.joined_at))) {
		profile.joinedAt = value.joined_at;
	}
	const following = count(value.following);
	if (following !== undefined) profile.following = following;
	const followers = count(value.followers);
	if (followers !== undefined) profile.followers = followers;
	const followingUrl = httpUrl(value.following_url);
	if (followingUrl) profile.followingUrl = followingUrl;
	const followersUrl = httpUrl(value.followers_url);
	if (followersUrl) profile.followersUrl = followersUrl;
	return profile;
}

/** Whether `user` is named by more than their handle: a mention knows only that. */
export const isNamed = (user: ShownUser): boolean => !user.nameless;
