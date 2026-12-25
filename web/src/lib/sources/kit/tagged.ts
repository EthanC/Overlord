// The people tagged in an item's pictures and videos (`TaggedPeople.svelte`). Pure, so it is
// unit-tested.

import type { FeedUser, JsonValue } from '#lib/api/types.ts';
import { feedUser, type ShownUser } from './post-context';

/** Most people named below one gallery. Mirrors `MAX_TAGGED` in `server/src/sources/media.rs`. */
export const MAX_TAGGED = 20;

/**
 * The people of a `tagged` field (`FeedUser`s) that can be named, in order. Accepts anything:
 * one without a name or handle is left out, and so is one named already (by handle in any
 * case, else by profile link, else by name).
 */
export function taggedPeople(value: JsonValue | FeedUser[] | undefined): ShownUser[] {
	if (!Array.isArray(value)) return [];
	const shown = new Map<string, ShownUser>();
	for (const entry of value as unknown[]) {
		if (shown.size === MAX_TAGGED) break;
		const user = feedUser(entry);
		if (!user) continue;
		const key = user.handle ? `@${user.handle.toLowerCase()}` : (user.url ?? user.name);
		if (!shown.has(key)) shown.set(key, user);
	}
	return [...shown.values()];
}
