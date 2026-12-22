// State of the media viewer (lightbox). Galleries open it with `mediaViewer.show`; the page
// mounts the one `MediaViewer` while it is open, so it outlives the feed row it was opened
// from (rows far from the viewport unmount).

import type { FeedMedia } from '#lib/api/types.ts';
import { RevealedMedia } from './explicit.svelte.ts';

/** Where a video opened in the viewer starts: where its inline player was. */
export interface VideoStart {
	/** Index of the video in the gallery. */
	index: number;
	/** Playback position, in seconds. */
	time: number;
}

class MediaViewerState {
	/** The gallery being viewed. */
	media = $state.raw<FeedMedia[]>([]);
	/** Index of the item shown. */
	index = $state(0);
	open = $state(false);
	/** Where the video opened at starts, if it was playing inline; taken once by the viewer. */
	start = $state.raw<VideoStart | null>(null);
	/** Playback speed of the viewer's videos: it carries from one to the next until closed. */
	rate = $state(1);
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
	 * revealed of the gallery's explicit media where it is shown (nothing, without one).
	 */
	show(
		media: FeedMedia[],
		index = 0,
		{ time, postUrl, revealed }: { time?: number; postUrl?: string; revealed?: RevealedMedia } = {}
	) {
		if (media.length === 0) return;
		this.media = media;
		this.index = Math.max(0, Math.min(index, media.length - 1));
		this.start = time === undefined ? null : { index: this.index, time };
		this.postUrl = postUrl;
		this.revealed = revealed ?? new RevealedMedia();
		this.rate = 1;
		this.open = true;
	}

	close() {
		this.open = false;
		this.start = null;
	}

	/** Where video `index` starts, in seconds: 0 unless it was handed over. Forgets it. */
	takeStart(index: number): number {
		const start = this.start;
		this.start = null;
		return start && start.index === index ? start.time : 0;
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
