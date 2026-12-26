// The profiles people's names preview (`ProfilePreview.svelte`): one answer an account, asked of
// the server when a card opens for it and again once it has grown old. A stored post holds
// none, and nothing is asked for a name nobody rests on.

import { api, ApiError } from '#lib/api/client.ts';
import type { FeedProfile } from '#lib/api/types.ts';
import { feedProfile, type ShownProfile } from './profile';

/** How old an answer may grow before a card that opens asks again. */
export const PROFILE_FRESH_MS = 5 * 60_000;
/** How long after a failed request the next one waits at least, and when no time is named. */
export const PROFILE_RETRY_MS = 15_000;
/** The longest a request is put off after one that failed. */
export const PROFILE_MAX_WAIT_MS = 15 * 60_000;
/** The most accounts remembered; the ones asked about longest ago are forgotten first. */
export const MAX_PROFILES_KEPT = 200;

/** Asks the server for the profile at `path` (`profilePath`). */
export type FetchProfile = (path: string) => Promise<FeedProfile>;

/** Why a card has no profile to show. */
export type ProfileTrouble =
	/** There is no such account, or none that is shown. */
	| { kind: 'unavailable' }
	/** Upstream limits the asking until about then, in ms since the epoch. */
	| { kind: 'limited'; until: number }
	/** The request failed. */
	| { kind: 'failed' };

/** What is known of one account's profile. */
export class KnownProfile {
	/** The last answer; none yet, or none to be had. */
	profile = $state.raw<ShownProfile>();
	/** Why there is no `profile`, once that is known. */
	trouble = $state.raw<ProfileTrouble>();
	/** When to ask next, in ms since the epoch: at once, at first. */
	dueAt = 0;
	asking = false;

	constructor(readonly path: string) {}

	/** Whether the first answer is awaited: a card holds the places of what it will show. */
	get pending(): boolean {
		return !this.profile && !this.trouble;
	}
}

/** The profiles of the accounts that names stand for. One per page (`profiles`). */
export class Profiles {
	#known = new Map<string, KnownProfile>();
	#fetch: FetchProfile;
	#now: () => number;

	constructor(fetch: FetchProfile, now: () => number = Date.now) {
		this.#fetch = fetch;
		this.#now = now;
	}

	/** What is known of the profile at `path`, asked for now unless the answer is fresh. */
	look(path: string): KnownProfile {
		const known = this.#known.get(path) ?? new KnownProfile(path);
		// The latest looked at is the last forgotten.
		this.#known.delete(path);
		this.#known.set(path, known);
		if (this.#known.size > MAX_PROFILES_KEPT) {
			const [oldest] = this.#known.keys();
			if (oldest !== undefined) this.#known.delete(oldest);
		}
		if (!known.asking && this.#now() >= known.dueAt) void this.#ask(known);
		return known;
	}

	async #ask(known: KnownProfile) {
		known.asking = true;
		known.trouble = undefined;
		try {
			known.profile = feedProfile(await this.#fetch(known.path));
			if (!known.profile) known.trouble = { kind: 'failed' };
			known.dueAt = this.#now() + PROFILE_FRESH_MS;
		} catch (error) {
			const { status, retryAfterMs } =
				error instanceof ApiError ? error : { status: 0, retryAfterMs: undefined };
			if (status === 404) {
				// No older answer stands either.
				known.profile = undefined;
				known.trouble = { kind: 'unavailable' };
				known.dueAt = this.#now() + PROFILE_FRESH_MS;
				return;
			}
			const wait = Math.min(Math.max(retryAfterMs ?? 0, PROFILE_RETRY_MS), PROFILE_MAX_WAIT_MS);
			known.dueAt = this.#now() + wait;
			// An older answer still says who it is.
			if (known.profile) return;
			known.trouble =
				status === 503 && retryAfterMs !== undefined
					? { kind: 'limited', until: this.#now() + retryAfterMs }
					: { kind: 'failed' };
		} finally {
			known.asking = false;
		}
	}
}

/** The page's profiles, asked of the Overlord server. */
export const profiles = new Profiles((path) => api.profile(path));
