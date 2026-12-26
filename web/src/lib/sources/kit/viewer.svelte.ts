// State of the media viewer (lightbox). Galleries open it with `mediaViewer.show`; the page
// mounts the one `MediaViewer` while it is open, so it outlives the feed row it was opened
// from (rows far from the viewport unmount).

import type { FeedMedia } from '#lib/api/types.ts';
import { RevealedMedia } from './explicit.svelte.ts';
import { miniPlayer } from './mini-player.svelte.ts';

/**
 * Where a video or an animated image opened in the viewer starts: where its inline player, or
 * the mini player, was.
 */
export interface PlaybackStart {
	/** Index of the item in the gallery. */
	index: number;
	/** A video's position, in seconds. */
	time: number;
	/** An animated image's frame (its index, from 0). */
	frame: number;
	/** Whether it was paused there: it then waits to be played. */
	paused: boolean;
}

class MediaViewerState {
	/** The gallery being viewed. */
	media = $state.raw<FeedMedia[]>([]);
	/** Index of the item shown. */
	index = $state(0);
	open = $state(false);
	/** Where the item opened at starts, if it was playing elsewhere; taken once by the viewer. */
	start = $state.raw<PlaybackStart | null>(null);
	/**
	 * Playback speed of the viewer's videos and animated images: it carries from one to the next
	 * until closed.
	 */
	rate = $state(1);
	/**
	 * Which videos and animated images, by URL, were told to loop or not to, until closed: the
	 * others do as they do by themselves. Read as an item's player is made; no state.
	 */
	readonly loops = new Map<string, boolean>();
	/** Link to the post the gallery belongs to (`http(s)`), for the viewer's "Copy link" button. */
	postUrl = $state<string | undefined>();
	/**
	 * The explicit media revealed where the gallery is shown (its post, in its widget): the
	 * viewer hides what is not, and what it reveals is revealed there too.
	 */
	revealed = $state.raw(new RevealedMedia());

	/**
	 * Opens the viewer at item `index` of `media`. `time` is where that item, a video playing
	 * inline, was; `postUrl` the post's link, already checked (`httpUrl`); `revealed` what has been
	 * revealed of the gallery's explicit media where it is shown (nothing, without one). An item
	 * the mini player plays comes back from it: it closes, and the viewer goes on from where it
	 * was, paused if it was, at its speed, looping if it was told to.
	 */
	show(
		media: FeedMedia[],
		index = 0,
		{ time, postUrl, revealed }: { time?: number; postUrl?: string; revealed?: RevealedMedia } = {}
	) {
		if (media.length === 0) return;
		const at = Math.max(0, Math.min(index, media.length - 1));
		const item = media[at];
		const held = item && miniPlayer.holds(item, postUrl) ? miniPlayer.take() : null;
		this.media = media;
		this.index = at;
		this.start = held
			? { index: at, time: held.time, frame: held.frame, paused: held.paused }
			: time === undefined
				? null
				: { index: at, time, frame: 0, paused: false };
		this.postUrl = postUrl;
		this.revealed = revealed ?? new RevealedMedia();
		this.rate = held?.rate ?? 1;
		this.loops.clear();
		if (item && held?.loop !== undefined) this.loops.set(item.url, held.loop);
		this.open = true;
	}

	close() {
		this.open = false;
		this.start = null;
	}

	/**
	 * Where item `index` starts, and whether it waits there paused: `null`, from the start, unless
	 * it was handed over. Forgets it.
	 */
	takeStart(index: number): PlaybackStart | null {
		const start = this.start;
		this.start = null;
		return start?.index === index ? start : null;
	}

	/** Shows item `index`. */
	go(index: number) {
		if (index >= 0 && index < this.media.length) this.index = index;
	}

	/** Whether there is an item before the one shown. */
	get hasPrevious() {
		return this.index > 0;
	}

	/** Whether there is an item after the one shown. */
	get hasNext() {
		return this.index < this.media.length - 1;
	}

	/** Moves `delta` items on, stopping at the first and last item. */
	step(delta: number) {
		const count = this.media.length;
		if (count > 0) this.index = Math.max(0, Math.min(count - 1, this.index + delta));
	}
}

export const mediaViewer = new MediaViewerState();

/** Loads the viewer's component; it is only needed once an item is opened. */
export const loadMediaViewer = () => import('./MediaViewer.svelte');
