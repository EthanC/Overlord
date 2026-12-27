// The animation a count in a post's metrics row plays over its icon (`MetricAnimation.svelte`):
// the one X gives the likes of a campaign's posts; `FeedAnimation` in
// `server/src/sources/animation.rs`. What of a payload is played, which files are, and how many
// play at once. Pure, so it is unit-tested; `metric-animation-player.ts` loads and shows them.

import { isSafeVideoUrl } from './gallery';

/** An animation ready to play: its Lottie file, and the moment it stops playing, in milliseconds. */
export interface ShownAnimation {
	url: string;
	until?: number;
}

/** What a Lottie file holds, as far as it is looked at; the player reads the rest. */
export interface LottieFile {
	/** Frames a second. */
	fr: number;
	/** The first frame, and the one after the last. */
	ip: number;
	op: number;
	w: number;
	h: number;
	layers: unknown[];
}

/** Largest file played, in characters: X's is 21,525. */
export const MAX_FILE_LENGTH = 1_000_000;
/** Longest animation played, in seconds: X's is 1. */
export const MAX_SECONDS = 5;
/**
 * Most animations that play by themselves at once on a page. A post first seen past it waits for
 * its turn, and a count that changes past it plays none. The pointer's own is not counted.
 */
export const MAX_PLAYING = 8;

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

const isPositive = (value: unknown): value is number =>
	typeof value === 'number' && Number.isFinite(value) && value > 0;

/**
 * The animation of a `FeedAnimation`, or `undefined` without one whose file is at a safe address.
 * An end that is no date is taken as passed: it was meant to have one.
 */
export function feedAnimation(value: unknown): ShownAnimation | undefined {
	if (!isRecord(value) || typeof value.url !== 'string') return undefined;
	const url = value.url.trim();
	// A file at an address, like a video: no `data:` URL.
	if (!url || !isSafeVideoUrl(url)) return undefined;
	if (value.until === undefined || value.until === null) return { url };
	const until = typeof value.until === 'string' ? Date.parse(value.until) : Number.NaN;
	return Number.isFinite(until) ? { url, until } : undefined;
}

/** Whether `asset` is a file of its own (a picture, a sound) that the player would go and get. */
const isElsewhere = (asset: unknown) =>
	isRecord(asset) && typeof asset.p === 'string' && !asset.p.startsWith('data:image/');

/**
 * Whether `file` is a Lottie animation that is played: a few seconds of shapes, whole in the
 * file. One that needs pictures or fonts from elsewhere is not: it could name any address.
 */
export function isPlayable(file: unknown): file is LottieFile {
	if (!isRecord(file) || !Array.isArray(file.layers) || file.layers.length === 0) return false;
	const { fr, ip, op, w, h, assets, fonts } = file;
	if (!isPositive(fr) || !isPositive(w) || !isPositive(h)) return false;
	if (typeof ip !== 'number' || typeof op !== 'number') return false;
	const seconds = (op - ip) / fr;
	if (!(seconds > 0 && seconds <= MAX_SECONDS)) return false;
	if (Array.isArray(assets) && assets.some(isElsewhere)) return false;
	return !(isRecord(fonts) && Array.isArray(fonts.list) && fonts.list.length > 0);
}

/** Gives a place back; again does nothing. */
export type Release = () => void;

/** A number of places to play in, and those waiting for one, first come first served. */
export class PlaySlots {
	#free: number;
	#waiting = new Set<(release: Release) => void>();

	constructor(places: number) {
		this.#free = places;
	}

	/** Takes a place, if one is free. */
	take(): Release | undefined {
		if (this.#free === 0) return undefined;
		this.#free--;
		let held = true;
		return () => {
			if (!held) return;
			held = false;
			this.#free++;
			const [next] = this.#waiting;
			if (!next) return;
			this.#waiting.delete(next);
			const release = this.take();
			if (release) next(release);
		};
	}

	/** Calls `start` with a place: now, or once one is free. Returns how to stop waiting. */
	whenFree(start: (release: Release) => void): () => void {
		const release = this.take();
		if (release) {
			start(release);
			return () => {};
		}
		this.#waiting.add(start);
		return () => this.#waiting.delete(start);
	}
}
