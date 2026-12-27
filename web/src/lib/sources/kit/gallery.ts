// Layout, validation and labels of item galleries of pictures and videos (`Gallery.svelte`).
// Pure, so it is unit-tested.

import type { FeedImage, FeedMedia, FeedVideo, JsonValue } from '#lib/api/types.ts';

/** Most items a gallery holds; any beyond are ignored. Mirrors `MAX_MEDIA` in `server/src/sources/media.rs`. */
export const MAX_GALLERY_MEDIA = 20;

/** `'image'` or `'video'`. */
export type MediaKind = FeedMedia['type'];

/** Most tiles a gallery shows in the feed; the last one counts the rest ("+N"). */
export const MAX_GALLERY_TILES = 6;

/** Width / height of a gallery of two or more items. */
export const GALLERY_ASPECT = 16 / 9;

/** Width / height range a single item is shown at; beyond it the picture is cropped. */
export const SINGLE_ASPECT_RANGE = { min: 1 / 2, max: 3 } as const;

/** Tallest a gallery is, in rem; a narrower aspect makes it narrower instead. */
export const GALLERY_MAX_HEIGHT_REM = 24;

/** Grid placement of one tile: 1-based start line and span, as in CSS grid. */
export interface GalleryTile {
	/** Index of the item the tile shows. */
	index: number;
	column: number;
	columnSpan: number;
	row: number;
	rowSpan: number;
}

export interface GalleryLayout {
	columns: number;
	rows: number;
	tiles: GalleryTile[];
	/** Items without a tile of their own, counted on the last tile. */
	hidden: number;
}

/** `[column, columnSpan, row, rowSpan]` of a tile. */
type Area = readonly [number, number, number, number];
type TileCount = 1 | 2 | 3 | 4 | 5 | 6;

/** The grid and each tile's area, by number of tiles (at most `MAX_GALLERY_TILES`). */
const AREAS: Record<TileCount, { columns: number; rows: number; areas: readonly Area[] }> = {
	1: { columns: 1, rows: 1, areas: [[1, 1, 1, 1]] },
	2: {
		columns: 2,
		rows: 1,
		areas: [
			[1, 1, 1, 1],
			[2, 1, 1, 1]
		]
	},
	// One tall image on the left, two stacked on the right.
	3: {
		columns: 2,
		rows: 2,
		areas: [
			[1, 1, 1, 2],
			[2, 1, 1, 1],
			[2, 1, 2, 1]
		]
	},
	4: {
		columns: 2,
		rows: 2,
		areas: [
			[1, 1, 1, 1],
			[2, 1, 1, 1],
			[1, 1, 2, 1],
			[2, 1, 2, 1]
		]
	},
	// Two on top, three below.
	5: {
		columns: 6,
		rows: 2,
		areas: [
			[1, 3, 1, 1],
			[4, 3, 1, 1],
			[1, 2, 2, 1],
			[3, 2, 2, 1],
			[5, 2, 2, 1]
		]
	},
	6: {
		columns: 3,
		rows: 2,
		areas: [
			[1, 1, 1, 1],
			[2, 1, 1, 1],
			[3, 1, 1, 1],
			[1, 1, 2, 1],
			[2, 1, 2, 1],
			[3, 1, 2, 1]
		]
	}
};

/** How a gallery of `count` items is laid out. */
export function galleryLayout(count: number): GalleryLayout {
	const images = Math.max(0, Math.min(Math.floor(count), MAX_GALLERY_MEDIA));
	if (images === 0) return { columns: 1, rows: 1, tiles: [], hidden: 0 };
	const shown = Math.min(images, MAX_GALLERY_TILES) as TileCount;
	const { columns, rows, areas } = AREAS[shown];
	return {
		columns,
		rows,
		tiles: areas.map(([column, columnSpan, row, rowSpan], index) => ({
			index,
			column,
			columnSpan,
			row,
			rowSpan
		})),
		hidden: images - shown
	};
}

/** Width / height to show a single item at: its own, within `SINGLE_ASPECT_RANGE`. */
export function singleAspect(media: Pick<FeedImage, 'width' | 'height'>): number {
	const { width, height } = media;
	if (!width || !height || width <= 0 || height <= 0) return GALLERY_ASPECT;
	return Math.min(SINGLE_ASPECT_RANGE.max, Math.max(SINGLE_ASPECT_RANGE.min, width / height));
}

const DATA_IMAGE = /^data:image\/(?:png|apng|jpeg|gif|webp|avif|svg\+xml)[;,]/i;

/** Whether `url` is a path on this server (`/demo/a.mp4`), not a protocol-relative URL. */
const isLocalPath = (url: string) => url.startsWith('/') && !url.startsWith('//');

/** Whether `url` is `http(s)`. */
function isHttp(url: string): boolean {
	try {
		const { protocol } = new URL(url);
		return protocol === 'https:' || protocol === 'http:';
	} catch {
		return false;
	}
}

/** Whether `url` may be shown as an image: `http(s)`, an image `data:` URL or a path on this server. */
export function isSafeImageUrl(url: string): boolean {
	return DATA_IMAGE.test(url) || isLocalPath(url) || isHttp(url);
}

/**
 * The format of the image at `url`, lowercase: its `data:` type (`gif`, `svg+xml`), else its
 * path's extension (`png`). `undefined` when neither says.
 */
export function imageFormat(url: string): string | undefined {
	const data = /^data:image\/([a-z0-9.+-]+)[;,]/i.exec(url);
	if (data) return data[1]?.toLowerCase();
	if (url.startsWith('data:')) return undefined;
	try {
		// A path on this server (`/demo/a.gif`) has an extension too; the base only resolves it.
		const { pathname } = new URL(url, 'http://localhost');
		return /\.([a-z0-9]{1,5})$/i.exec(pathname)?.[1]?.toLowerCase();
	} catch {
		return undefined;
	}
}

/** Badge of each format an image can animate in. A PNG that animates is an APNG. */
const ANIMATION_BADGES: Record<string, string> = {
	gif: 'GIF',
	apng: 'APNG',
	png: 'APNG',
	webp: 'WEBP',
	avif: 'AVIF',
	svg: 'SVG',
	'svg+xml': 'SVG'
};

/** Formats taken for animated when the payload does not say: other formats are mostly still. */
const ANIMATED_FORMATS = new Set(['gif', 'apng']);

/**
 * The badge of an animated image ("GIF", "APNG", "WEBP", "AVIF"), or `undefined` for a still
 * one. The payload's `animated` decides; without it, GIFs and APNGs (by `imageFormat`) are
 * animated. An animated image of no known format is a "GIF", as people call them.
 */
export function animationBadge(image: Pick<FeedImage, 'url' | 'animated'>): string | undefined {
	const format = imageFormat(image.url);
	const animated = image.animated ?? (format !== undefined && ANIMATED_FORMATS.has(format));
	if (!animated) return undefined;
	return (format && ANIMATION_BADGES[format]) ?? 'GIF';
}

/** Whether `url` may be played as a video: `http(s)` or a path on this server. */
export function isSafeVideoUrl(url: string): boolean {
	return isLocalPath(url) || isHttp(url);
}

const dimension = (value: JsonValue | undefined) =>
	typeof value === 'number' && Number.isFinite(value) && value > 0 ? value : undefined;

const text = (value: JsonValue | undefined) =>
	typeof value === 'string' && value.trim() ? value.trim() : undefined;

/** One entry of a `media` (or `images`) field, if it can be shown. Untagged entries are images. */
function mediaEntry(entry: JsonValue): FeedMedia | undefined {
	if (!entry || typeof entry !== 'object' || Array.isArray(entry)) return undefined;
	const { type = 'image', url, width, height, alt } = entry;
	if (typeof url !== 'string') return undefined;
	let media: FeedMedia;
	if (type === 'image') {
		if (!isSafeImageUrl(url)) return undefined;
		const image: FeedImage & { type: 'image' } = { type, url };
		if (typeof entry.animated === 'boolean') image.animated = entry.animated;
		media = image;
	} else if (type === 'video') {
		if (!isSafeVideoUrl(url)) return undefined;
		const video: FeedVideo & { type: 'video' } = { type, url };
		const poster = text(entry.poster);
		if (poster && isSafeImageUrl(poster)) video.poster = poster;
		const duration = dimension(entry.duration);
		if (duration) video.duration = duration;
		if (entry.loop === true) video.loop = true;
		if (entry.stream === true) video.stream = true;
		if (entry.live === true) video.live = true;
		if (entry.audio === true) video.audio = true;
		const { views } = entry;
		if (typeof views === 'number' && Number.isFinite(views) && views >= 0) {
			video.views = Math.floor(views);
		}
		media = video;
	} else {
		return undefined;
	}
	const w = dimension(width);
	const h = dimension(height);
	if (w && h) {
		media.width = w;
		media.height = h;
	}
	const description = text(alt);
	if (description) media.alt = description;
	if (entry.explicit === true) media.explicit = true;
	return media;
}

/**
 * The items of a payload's `media` field (`FeedMedia`s) that can be shown, at most
 * `MAX_GALLERY_MEDIA`. Accepts anything: entries that are not `FeedMedia`s or have an unsafe
 * URL are skipped, and entries without a `type` are images (so an `images` field of
 * `FeedImage`s reads too).
 */
export function galleryMedia(
	value: JsonValue | FeedMedia[] | FeedImage[] | undefined
): FeedMedia[] {
	if (!Array.isArray(value)) return [];
	const media: FeedMedia[] = [];
	for (const entry of value as JsonValue[]) {
		const item = mediaEntry(entry);
		if (!item) continue;
		media.push(item);
		if (media.length === MAX_GALLERY_MEDIA) break;
	}
	return media;
}

/** The gallery of a payload: its `media` field, else its older `images` field. */
export function payloadMedia(payload: JsonValue | undefined): FeedMedia[] {
	if (!payload || typeof payload !== 'object' || Array.isArray(payload)) return [];
	return galleryMedia(payload.media ?? payload.images);
}

const NOUNS: Record<MediaKind, [string, string]> = {
	image: ['image', 'images'],
	video: ['video', 'videos']
};

/** Whether `item` is sound alone: a video with `audio`. */
export const isAudio = (item: Pick<FeedMedia, 'type'> & { audio?: boolean }): boolean =>
	item.type === 'video' && item.audio === true;

const plural = (count: number, kind: MediaKind) => `${count} ${NOUNS[kind][count === 1 ? 0 : 1]}`;

/** "2 images and 1 video": how many of each kind `media` holds. */
export function mediaCount(media: readonly Pick<FeedMedia, 'type'>[]): string {
	const images = media.filter((item) => item.type === 'image').length;
	const videos = media.length - images;
	if (!videos) return plural(images, 'image');
	if (!images) return plural(videos, 'video');
	return `${plural(images, 'image')} and ${plural(videos, 'video')}`;
}

/** Accessible name of a gallery: "Video", "Audio", or "Gallery of 2 images and 1 video". */
export function galleryLabel(
	media: readonly (Pick<FeedMedia, 'type'> & { audio?: boolean })[]
): string {
	const [only] = media;
	if (media.length === 1 && only) {
		return isAudio(only) ? 'Audio' : only.type === 'video' ? 'Video' : 'Image';
	}
	return `Gallery of ${mediaCount(media)}`;
}

/**
 * How many a video says have seen it, in words: "38.6K views", or "31.2K watching" while it is
 * `live`; of sound alone, "1.2K listeners" and "12 listening". `undefined` without a count.
 * `format` writes the number (`formatCount`).
 */
export function viewsLabel(
	video: Pick<FeedVideo, 'views' | 'live' | 'audio'>,
	format: (count: number) => string
): string | undefined {
	const { views } = video;
	if (views === undefined) return undefined;
	const count = format(views);
	if (video.live) return `${count} ${video.audio ? 'listening' : 'watching'}`;
	const noun = video.audio ? 'listener' : 'view';
	return `${count} ${noun}${views === 1 ? '' : 's'}`;
}

/**
 * Tooltip of a tile: what the "+N" tile stands for ("3 more images", "3 more: 2 images and 1
 * video"), else the item's description. Empty when there is nothing to say (no tooltip).
 */
export function tileTooltip(
	alt: string | undefined,
	hidden: readonly Pick<FeedMedia, 'type'>[] = []
): string {
	const count = hidden.length;
	if (count === 0) return alt ?? '';
	const kinds = new Set(hidden.map((item) => item.type));
	const [kind] = kinds;
	if (kinds.size === 1 && kind) return `${count} more ${NOUNS[kind][count === 1 ? 0 : 1]}`;
	return `${count} more: ${mediaCount(hidden)}`;
}

/**
 * Accessible name of the tile showing item `index` of `count`: "Video 2 of 4: A cat". A video of
 * sound alone is `'audio'`.
 */
export function tileLabel(
	index: number,
	count: number,
	kind: MediaKind | 'audio' = 'image',
	alt?: string,
	hidden = 0
): string {
	const noun = kind === 'audio' ? 'Audio' : kind === 'video' ? 'Video' : 'Image';
	const position = count > 1 ? `${noun} ${index + 1} of ${count}` : noun;
	const name = alt ? `${position}: ${alt}` : position;
	return hidden > 0 ? `${name}, and ${hidden} more` : name;
}

/**
 * Accessible name of the tile showing item `index` of `count` while it is explicit and still
 * blurred: "Reveal explicit video 2 of 4". Its description waits for the reveal.
 */
export function revealLabel(index: number, count: number, kind: MediaKind = 'image'): string {
	const position = count > 1 ? `${kind} ${index + 1} of ${count}` : kind;
	return `Reveal explicit ${position}`;
}

/**
 * Accessible name of the button that blurs the explicit item `index` of `count` again once it is
 * revealed: "Hide explicit video 2 of 4".
 */
export function hideLabel(index: number, count: number, kind: MediaKind = 'image'): string {
	const position = count > 1 ? `${kind} ${index + 1} of ${count}` : kind;
	return `Hide explicit ${position}`;
}

/** A playback time as "m:ss", or "h:mm:ss" from an hour on. Not a number counts as 0. */
export function formatTime(seconds: number): string {
	const total = Number.isFinite(seconds) && seconds > 0 ? Math.floor(seconds) : 0;
	const s = total % 60;
	const m = Math.floor(total / 60) % 60;
	const h = Math.floor(total / 3600);
	const ss = String(s).padStart(2, '0');
	return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`;
}

/** A playback time in words, for screen readers: "1 minute 5 seconds". */
export function spokenTime(seconds: number): string {
	const total = Number.isFinite(seconds) && seconds > 0 ? Math.floor(seconds) : 0;
	const parts: [number, string][] = [
		[Math.floor(total / 3600), 'hour'],
		[Math.floor(total / 60) % 60, 'minute'],
		[total % 60, 'second']
	];
	const words = parts
		.filter(([value]) => value > 0)
		.map(([value, unit]) => `${value} ${unit}${value === 1 ? '' : 's'}`);
	return words.length ? words.join(' ') : '0 seconds';
}
