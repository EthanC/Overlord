// Validation of link previews (`LinkPreview.svelte`): a card for a page an item links to. Pure,
// so it is unit-tested.

import type { FeedLinkPreview, JsonValue } from '#lib/api/types.ts';
import { animationBadge, isSafeImageUrl } from './gallery';
import { httpUrl } from './link';
import { clamp } from './note';

/** Longest title shown; longer ones are cut short. Mirrors `MAX_LINK_TITLE` in `server/src/sources/link_preview.rs`. */
export const MAX_LINK_TITLE = 200;

/** Longest description shown. Mirrors `MAX_LINK_DESCRIPTION` in `server/src/sources/link_preview.rs`. */
export const MAX_LINK_DESCRIPTION = 500;

/** Longest site name shown. */
export const MAX_LINK_SITE = 100;

/** Width / height of a picture without a size: that of the usual page preview image (1200x630). */
export const LINK_IMAGE_ASPECT = 1200 / 630;

/** The aspects a picture is shown at, cropped beyond: from 4:3 (a square logo would fill the post) to 3:1. */
export const LINK_IMAGE_ASPECT_RANGE = { min: 4 / 3, max: 3 } as const;

/** A preview's picture ready to show. */
export interface ShownLinkImage {
	url: string;
	/** Width / height to show it at, within `LINK_IMAGE_ASPECT_RANGE`. */
	aspect: number;
	/** Whether it animates (`animationBadge`), so it is paused unless the dashboard autoplays. */
	animated: boolean;
}

/** A link preview ready to show: a link, the site, and a title, description or picture. */
export interface ShownLinkPreview {
	/** `http(s)` only. */
	url: string;
	/** The site's name, else the link's host (without `www.`). */
	site: string;
	title?: string;
	description?: string;
	image?: ShownLinkImage;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/** `value` on one line (runs of whitespace as one space), trimmed and cut to `max` characters. */
const line = (value: unknown, max: number) =>
	typeof value === 'string' ? clamp(value.replace(/\s+/g, ' '), max) : undefined;

const dimension = (value: unknown) =>
	typeof value === 'number' && Number.isFinite(value) && value > 0 ? value : undefined;

/** The aspect to show a picture of `width` by `height` at: its own, within `LINK_IMAGE_ASPECT_RANGE`. */
export function linkImageAspect(width: unknown, height: unknown): number {
	const w = dimension(width);
	const h = dimension(height);
	if (!w || !h) return LINK_IMAGE_ASPECT;
	const { min, max } = LINK_IMAGE_ASPECT_RANGE;
	return Math.min(max, Math.max(min, w / h));
}

/** A preview's picture (a `FeedImage`) that can be shown, or `undefined`. */
function linkImage(value: unknown): ShownLinkImage | undefined {
	if (!isRecord(value) || typeof value.url !== 'string') return undefined;
	const url = value.url.trim();
	if (!url || !isSafeImageUrl(url)) return undefined;
	const animated = typeof value.animated === 'boolean' ? value.animated : undefined;
	return {
		url,
		aspect: linkImageAspect(value.width, value.height),
		animated: animationBadge({ url, animated }) !== undefined
	};
}

/** The host of `url` without a leading `www.`. */
export function linkHost(url: string): string {
	return new URL(url).hostname.replace(/^www\./i, '');
}

/**
 * A `FeedLinkPreview` that can be shown, or `undefined`. Accepts anything: a preview without an
 * `http(s)` link, or with neither title, description nor a picture that can be shown, is none.
 * Text is put on one line, trimmed and cut short; a missing site name is the link's host.
 */
export function feedLinkPreview(
	value: JsonValue | FeedLinkPreview | undefined
): ShownLinkPreview | undefined {
	if (!isRecord(value)) return undefined;
	const url = httpUrl(value.url);
	if (!url) return undefined;
	const title = line(value.title, MAX_LINK_TITLE);
	const description = line(value.description, MAX_LINK_DESCRIPTION);
	const image = linkImage(value.image);
	if (!title && !description && !image) return undefined;
	const preview: ShownLinkPreview = {
		url,
		site: line(value.site_name, MAX_LINK_SITE) ?? linkHost(url)
	};
	if (image) preview.image = image;
	if (title) preview.title = title;
	if (description) preview.description = description;
	return preview;
}

/** The link preview of a payload: its `link_preview` field. */
export function payloadLinkPreview(payload: unknown): ShownLinkPreview | undefined {
	return isRecord(payload) ? feedLinkPreview(payload.link_preview as JsonValue) : undefined;
}
