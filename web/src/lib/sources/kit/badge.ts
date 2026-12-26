// Validation of the badges beside a person's name (`UserBadges.svelte`): a `FeedBadge`, such as
// a verified check or a "Bot" tag. Pure, so it is unit-tested.

import type { FeedBadge, FeedBadgeIcon, FeedBadgeTone, JsonValue } from '#lib/api/types.ts';
import { isSafeImageUrl } from './gallery';
import { httpUrl } from './link';
import { clamp } from './note';

/** Most badges shown per person; the rest are dropped. Mirrors `MAX_BADGES` in `server/src/sources/badge.rs`. */
export const MAX_BADGES = 4;

/** Longest label shown; longer ones are cut short. Mirrors `MAX_BADGE_LABEL` in `server/src/sources/badge.rs`. */
export const MAX_BADGE_LABEL = 40;

const ICONS: readonly FeedBadgeIcon[] = [
	'check',
	'bot',
	'shield',
	'star',
	'crown',
	'lock',
	'building'
];
const TONES: readonly FeedBadgeTone[] = ['muted', 'info', 'success', 'warning', 'destructive'];

/** A badge ready to show: a label, and an icon or a picture to show instead of it. */
export interface ShownBadge {
	label: string;
	/** A known icon, shown instead of the label (and of a picture that fails to load). */
	icon?: FeedBadgeIcon;
	/** A safe picture URL (`isSafeImageUrl`), shown instead of the icon and the label. */
	image?: string;
	tone: FeedBadgeTone;
	/** The handle of the account it stands for (an organization's), without `@`. */
	handle?: string;
	/** That account's page (`httpUrl`); only beside a handle. */
	url?: string;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/**
 * A `FeedBadge` that can be shown, or `undefined` without a label. An unknown icon is none (the
 * label shows as a tag), an unsafe picture or link is dropped, and an unknown tone is `muted`.
 */
export function feedBadge(value: JsonValue | FeedBadge | undefined): ShownBadge | undefined {
	if (!isRecord(value)) return undefined;
	const label = clamp(value.label, MAX_BADGE_LABEL);
	if (!label) return undefined;
	const tone = TONES.includes(value.tone as FeedBadgeTone)
		? (value.tone as FeedBadgeTone)
		: 'muted';
	const badge: ShownBadge = { label, tone };
	const image = typeof value.image === 'string' ? value.image.trim() : '';
	if (image && isSafeImageUrl(image)) badge.image = image;
	if (ICONS.includes(value.icon as FeedBadgeIcon)) badge.icon = value.icon as FeedBadgeIcon;
	const handle = typeof value.handle === 'string' ? value.handle.trim().replace(/^@/, '') : '';
	if (handle) {
		badge.handle = handle;
		const url = httpUrl(value.url);
		if (url) badge.url = url;
	}
	return badge;
}

/**
 * The badges in `value` (a person's `badges` field) that can be shown, in order, at most
 * `MAX_BADGES`. Accepts anything: entries without a label are skipped, and so is a badge with
 * the same label as one before it.
 */
export function feedBadges(value: unknown): ShownBadge[] {
	if (!Array.isArray(value)) return [];
	const badges: ShownBadge[] = [];
	const seen = new Set<string>();
	for (const entry of value.slice(0, MAX_BADGES * 4)) {
		const badge = feedBadge(entry as JsonValue);
		if (!badge || seen.has(badge.label)) continue;
		seen.add(badge.label);
		badges.push(badge);
		if (badges.length === MAX_BADGES) break;
	}
	return badges;
}
