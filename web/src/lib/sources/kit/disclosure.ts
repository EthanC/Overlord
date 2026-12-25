// Validation of an item's disclosures (`Disclosures.svelte`). Pure, so it is unit-tested.

import type { FeedDisclosure, FeedDisclosureKind, JsonValue } from '#lib/api/types.ts';
import { clamp } from './note';

/** Most disclosures shown of one post. Mirrors `MAX_DISCLOSURES` in `server/src/sources/disclosure.rs`. */
export const MAX_DISCLOSURES = 4;

/** Longest label shown; longer ones are cut short. Mirrors `MAX_DISCLOSURE_LABEL` in `server/src/sources/disclosure.rs`. */
export const MAX_DISCLOSURE_LABEL = 100;

const KINDS: readonly FeedDisclosureKind[] = ['ai', 'paid', 'other'];

/** A disclosure ready to show: its label on one line, cut to length, with its kind resolved. */
export interface ShownDisclosure {
	label: string;
	kind: FeedDisclosureKind;
}

/**
 * The `FeedDisclosure`s of `value` that can be shown, in order. Accepts anything: one without a
 * label or repeating one is left out, and an unknown `kind` is `other`.
 */
export function feedDisclosures(
	value: JsonValue | FeedDisclosure[] | undefined
): ShownDisclosure[] {
	if (!Array.isArray(value)) return [];
	const shown: ShownDisclosure[] = [];
	for (const entry of value as unknown[]) {
		if (shown.length === MAX_DISCLOSURES) break;
		if (!entry || typeof entry !== 'object') continue;
		const { label: text, kind } = entry as Record<string, unknown>;
		if (typeof text !== 'string') continue;
		const label = clamp(text.replace(/\s+/g, ' '), MAX_DISCLOSURE_LABEL);
		if (!label || shown.some((known) => known.label === label)) continue;
		shown.push({ label, kind: KINDS.find((known) => known === kind) ?? 'other' });
	}
	return shown;
}
