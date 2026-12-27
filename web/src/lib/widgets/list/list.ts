// The List widget: its settings (the rows' style, size and limit) and its rows, read from the
// `ListItem`s a list source pushes. Pure, so it is unit-tested.

import type { FeedMedia, JsonValue } from '#lib/api/types.ts';
import { isSafeImageUrl } from '#lib/sources/kit/gallery.ts';
import { httpUrl } from '#lib/sources/kit/link.ts';
import { clamp } from '#lib/sources/kit/note.ts';
import { hueFor } from '#lib/sources/kit/post-context.ts';
import { feedLine, shownIcon, type ShownIcon, type ShownSpan } from '#lib/sources/kit/rich-text.ts';

/** Most actions a row shows. Mirrors `MAX_LIST_ACTIONS` in `server/src/sources/list.rs`. */
export const MAX_ACTIONS = 3;
/** Longest row title shown. */
export const MAX_TITLE = 100;
/** Longest row description shown (it shows on two lines at most). */
export const MAX_DESCRIPTION = 500;
/** Longest action label or avatar name shown. */
export const MAX_LABEL = 60;
/** Longest image description shown. */
export const MAX_ALT = 200;

/** Most items a list can be limited to: the slider's last number, before "All". */
export const MAX_LIMIT = 50;

/** The slider's position for "every item", just past `MAX_LIMIT`. */
export const NO_LIMIT_POSITION = MAX_LIMIT + 1;

/** The slider's position for a limit. */
export const limitPosition = (limit: number | null) => limit ?? NO_LIMIT_POSITION;

/** The limit at a slider position: past `MAX_LIMIT` is none. */
export const positionLimit = (position: number) =>
	position > MAX_LIMIT ? null : itemLimit(position);

export interface ListSettings extends Record<string, unknown> {
	/** How many of the list's first items to show; `null` shows every item. */
	limit: number | null;
}

export const DEFAULT_SETTINGS: ListSettings = { limit: null };

/** Avatar and picture size in pixels: that of shadcn's `ItemMedia` image in an `xs` item. */
export const MEDIA_PX = 24;

/** A limit on the number of items: a whole number from 1 to `MAX_LIMIT`, else none (`null`). */
export function itemLimit(value: unknown): number | null {
	if (typeof value !== 'number' || !Number.isFinite(value)) return null;
	const limit = Math.round(value);
	return limit >= 1 ? Math.min(limit, MAX_LIMIT) : null;
}

/** `settings` read leniently: the defaults where they are unknown; anything else dropped. */
export function listSettings(settings: Record<string, unknown>): ListSettings {
	return { limit: itemLimit(settings.limit) };
}

export interface ShownAction {
	label: string;
	url: string;
}

export type ShownMedia =
	| { type: 'avatar'; name: string; src?: string; hue: number }
	| { type: 'image'; src: string; alt: string };

export interface ShownRow {
	/** The item's id, unique among the rows shown. */
	id: string;
	media?: ShownMedia;
	title?: string;
	/** A small picture after the title; none without one. */
	titleIcon?: ShownIcon;
	/** Where the title links to (`http(s)`); none without a title. */
	url?: string;
	/** One line of formatted text (`feedLine`). */
	description?: ShownSpan[];
	actions: ShownAction[];
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	typeof value === 'object' && value !== null && !Array.isArray(value);

const imageUrl = (value: unknown) =>
	typeof value === 'string' && value.trim() && isSafeImageUrl(value.trim())
		? value.trim()
		: undefined;

/** One line of text: runs of whitespace as one space, trimmed and cut to `max` characters. */
const line = (value: unknown, max: number) =>
	typeof value === 'string' ? clamp(value.replace(/\s+/g, ' '), max) : undefined;

function shownMedia(value: unknown, title: string | undefined): ShownMedia | undefined {
	if (!isRecord(value)) return undefined;
	const src = imageUrl(value.src);
	if (value.type === 'image') {
		return src ? { type: 'image', src, alt: line(value.alt, MAX_ALT) ?? '' } : undefined;
	}
	if (value.type !== 'avatar') return undefined;
	const name = line(value.name, MAX_LABEL) ?? title ?? '';
	// Without a picture the avatar shows initials, so it needs a name to take them from.
	if (!src && !/[\p{L}\p{N}]/u.test(name)) return undefined;
	const hue =
		typeof value.hue === 'number' && Number.isFinite(value.hue)
			? ((Math.round(value.hue) % 360) + 360) % 360
			: hueFor(name);
	return src ? { type: 'avatar', name, src, hue } : { type: 'avatar', name, hue };
}

function shownActions(value: unknown): ShownAction[] {
	if (!Array.isArray(value)) return [];
	const actions: ShownAction[] = [];
	for (const action of value) {
		if (actions.length >= MAX_ACTIONS) break;
		if (!isRecord(action)) continue;
		const label = line(action.label, MAX_LABEL);
		const url = httpUrl(action.url);
		if (label && url) actions.push({ label, url });
	}
	return actions;
}

/**
 * A list item (a `ListItem` from the server) made safe to show, or `undefined` without an id or anything to show. Accepts
 * anything: media without a safe picture (or, for an avatar, a name for its initials),
 * actions without a label and an `http(s)` link and a title link that is not `http(s)` are
 * left out; texts are put on one line,
 * trimmed and cut to length; at most `MAX_ACTIONS` actions.
 */
export function shownRow(value: unknown): ShownRow | undefined {
	if (!isRecord(value) || typeof value.id !== 'string' || !value.id) return undefined;
	const title = line(value.title, MAX_TITLE);
	const description = feedLine(value.description as JsonValue, MAX_DESCRIPTION);
	const media = shownMedia(value.media, title);
	const actions = shownActions(value.actions);
	if (!title && !description && !media && actions.length === 0) return undefined;
	const row: ShownRow = { id: value.id, actions };
	if (media) row.media = media;
	if (title) row.title = title;
	const titleIcon = title ? shownIcon(value.title_icon) : undefined;
	if (titleIcon) row.titleIcon = titleIcon;
	const url = title ? httpUrl(value.url) : undefined;
	if (url) row.url = url;
	if (description) row.description = description;
	return row;
}

/**
 * A row's square picture as the media viewer shows it: described by its own description, else
 * by the row's title. `undefined` for a row without one (an avatar is none).
 */
export function rowPicture(row: ShownRow): FeedMedia | undefined {
	if (row.media?.type !== 'image') return undefined;
	const alt = row.media.alt || row.title;
	return alt ? { type: 'image', url: row.media.src, alt } : { type: 'image', url: row.media.src };
}

/**
 * The rows to show for a list, in its order: its items that can be shown (`shownRow`), each
 * id once (the first), at most `limit` of them (`null` for all).
 */
export function shownRows(items: readonly unknown[], limit: number | null): ShownRow[] {
	const rows: ShownRow[] = [];
	const seen = new Set<string>();
	for (const item of items) {
		if (limit !== null && rows.length >= limit) break;
		const row = shownRow(item);
		if (!row || seen.has(row.id)) continue;
		seen.add(row.id);
		rows.push(row);
	}
	return rows;
}
