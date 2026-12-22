// Validation of item notes (`Note.svelte`). Pure, so it is unit-tested.

import type { FeedNote, FeedNoteTone, JsonValue } from '#lib/api/types.ts';

/** Longest note text shown; longer ones are cut short. Mirrors `MAX_NOTE_TEXT` in `server/src/sources/note.rs`. */
export const MAX_NOTE_TEXT = 1000;

/** Longest note title shown. Mirrors `MAX_NOTE_TITLE` in `server/src/sources/note.rs`. */
export const MAX_NOTE_TITLE = 100;

const TONES: readonly FeedNoteTone[] = ['info', 'warning', 'destructive'];

/** A note ready to show: trimmed, cut to length, with its tone resolved. */
export interface ShownNote {
	text: string;
	title?: string;
	tone: FeedNoteTone;
}

/** `value` trimmed and cut to `max` characters (the last one an ellipsis), if it is a non-empty string. */
export function clamp(value: unknown, max: number): string | undefined {
	if (typeof value !== 'string') return undefined;
	const text = value.trim();
	if (!text) return undefined;
	const chars = Array.from(text);
	return chars.length <= max ? text : `${chars.slice(0, max - 1).join('')}…`;
}

/**
 * A `FeedNote` that can be shown, or `undefined`. Accepts anything: a value without a
 * non-empty `text` is no note, an empty `title` is none, and an unknown `tone` is `info`.
 */
export function feedNote(value: JsonValue | FeedNote | undefined): ShownNote | undefined {
	if (!value || typeof value !== 'object' || Array.isArray(value)) return undefined;
	const record = value as Record<string, unknown>;
	const text = clamp(record.text, MAX_NOTE_TEXT);
	if (!text) return undefined;
	const tone = TONES.find((known) => known === record.tone) ?? 'info';
	const title = clamp(record.title, MAX_NOTE_TITLE);
	return title ? { text, title, tone } : { text, tone };
}

/** The note of a payload: its `note` field. */
export function payloadNote(payload: JsonValue | undefined): ShownNote | undefined {
	if (!payload || typeof payload !== 'object' || Array.isArray(payload)) return undefined;
	return feedNote(payload.note);
}
