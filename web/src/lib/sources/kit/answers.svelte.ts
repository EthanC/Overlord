// What the cards at a post's lines show (`hover-preview.svelte.ts`): the profiles people's names
// preview and the posts that replies are to. One answer each, asked of the server when a card
// opens for it and again once it has grown old. A stored post holds none, and nothing is asked
// for a line nobody rests on.

import { api, ApiError } from '#lib/api/client.ts';
import { formatZonedTime } from '#lib/time.svelte.ts';
import { feedPost } from './parent-post';
import { feedProfile } from './profile';

/** How old an answer may grow before a card that opens asks again. */
export const FRESH_MS = 5 * 60_000;
/** How long after a failed request the next one waits at least, and when no time is named. */
export const RETRY_MS = 15_000;
/** The longest a request is put off after one that failed. */
export const MAX_WAIT_MS = 15 * 60_000;
/** The most answers of a kind remembered; the ones looked at longest ago are forgotten first. */
export const MAX_KEPT = 200;

/** Why a card has no answer to show. */
export type Trouble =
	/** There is no such account or post, or none that is shown. */
	| { kind: 'unavailable' }
	/** Upstream limits the asking until about then, in ms since the epoch. */
	| { kind: 'limited'; until: number }
	/** The request failed. */
	| { kind: 'failed' };

/** The card's line for `trouble`; what is missing says it in its own words. */
export function troubleLine(
	trouble: Trouble,
	words: { unavailable: string; failed: string }
): string {
	if (trouble.kind !== 'limited') return words[trouble.kind];
	return `Encountered a rate-limit. Expected to reset at ${formatZonedTime(trouble.until)}.`;
}

/** What is known of what the server tells at one path. */
export class KnownAnswer<T> {
	/** The last answer; none yet, or none to be had. */
	value = $state.raw<T>();
	/** Why there is no `value`, once that is known. */
	trouble = $state.raw<Trouble>();
	/** When to ask next, in ms since the epoch: at once, at first. */
	dueAt = 0;
	asking = false;

	constructor(readonly path: string) {}

	/** Whether the first answer is awaited: a card holds the places of what it will show. */
	get pending(): boolean {
		return !this.value && !this.trouble;
	}
}

/** The answers of one kind, by the path each is told at. */
export class Answers<Told, T> {
	#known = new Map<string, KnownAnswer<T>>();
	#fetch: (path: string) => Promise<Told>;
	#read: (told: Told) => T | undefined;
	#now: () => number;

	/** `fetch` asks the server for what is at a path; `read` checks it, giving none to a bad one. */
	constructor(
		fetch: (path: string) => Promise<Told>,
		read: (told: Told) => T | undefined,
		now: () => number = () => Date.now()
	) {
		this.#fetch = fetch;
		this.#read = read;
		this.#now = now;
	}

	/** What is known of what is at `path`, asked for now unless the answer is fresh. */
	look(path: string): KnownAnswer<T> {
		const known = this.#known.get(path) ?? new KnownAnswer<T>(path);
		// The latest looked at is the last forgotten.
		this.#known.delete(path);
		this.#known.set(path, known);
		if (this.#known.size > MAX_KEPT) {
			const [oldest] = this.#known.keys();
			if (oldest !== undefined) this.#known.delete(oldest);
		}
		if (!known.asking && this.#now() >= known.dueAt) void this.#ask(known);
		return known;
	}

	async #ask(known: KnownAnswer<T>) {
		known.asking = true;
		known.trouble = undefined;
		try {
			known.value = this.#read(await this.#fetch(known.path));
			if (!known.value) known.trouble = { kind: 'failed' };
			known.dueAt = this.#now() + FRESH_MS;
		} catch (error) {
			const { status, retryAfterMs } =
				error instanceof ApiError ? error : { status: 0, retryAfterMs: undefined };
			if (status === 404) {
				// No older answer stands either.
				known.value = undefined;
				known.trouble = { kind: 'unavailable' };
				known.dueAt = this.#now() + FRESH_MS;
				return;
			}
			const wait = Math.min(Math.max(retryAfterMs ?? 0, RETRY_MS), MAX_WAIT_MS);
			known.dueAt = this.#now() + wait;
			// An older answer still says what it said.
			if (known.value) return;
			known.trouble =
				status === 503 && retryAfterMs !== undefined
					? { kind: 'limited', until: this.#now() + retryAfterMs }
					: { kind: 'failed' };
		} finally {
			known.asking = false;
		}
	}
}

/** The page's profiles, asked of the Overlord server (`profilePath`). */
export const profiles = new Answers((path) => api.profile(path), feedProfile);

/** The posts that the page's replies are to (`postPath`). */
export const parentPosts = new Answers((path) => api.post(path), feedPost);
