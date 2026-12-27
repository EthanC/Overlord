// Explicit media (`FeedImage.explicit`, `FeedVideo.explicit`): shown blurred, under the word
// "Explicit" (`ExplicitLabel`), until it is clicked, unless the dashboard's "Blur Explicit
// Media" is off; the tile it was revealed in has a button that hides it again (`HideButton`).
// What has been revealed is kept per widget (`RevealedMedia`, which
// `WidgetHost` provides) and, within it, per item (`FeedRow` narrows it to its item's), by URL.
// So a reveal is of the picture clicked, where it was clicked: its gallery and the media viewer
// opened from it share it, and it holds when the feed row unmounts as it scrolls away, while
// another widget showing the same post, or another post with the same picture, still hides
// it. It is kept in memory alone, so loading the page again hides everything once more.

import { createContext } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';

import type { FeedMedia } from '#lib/api/types.ts';
import { isAudio } from './gallery';

/**
 * The blur's radius, as a share of the shorter side of the box the media shows in. Keep in step
 * with `explicit-veil` in `app.css` (`8cqmin`), which blurs what lies in a size container; the
 * viewer, which knows its boxes' sizes, says the radius itself (`veilRadius`).
 */
export const VEIL_SHARE = 0.08;

/** The blur's radius, in pixels, for media shown `width` by `height`. */
export function veilRadius({ width, height }: { width: number; height: number }): number {
	return Math.max(1, Math.round(Math.min(width, height) * VEIL_SHARE));
}

/** Most URLs remembered as revealed; past it the oldest is forgotten (and hidden again). */
export const MAX_REVEALED = 2000;

/**
 * The explicit media revealed in one place since the page loaded: a widget, or one item of it
 * (`of`).
 */
export class RevealedMedia {
	/** What is revealed in the widget: each URL after the place it was revealed in. */
	#keys: SvelteSet<string>;
	/** The place within the widget: empty, or an item's. */
	#place: string;

	/** Without arguments, a place of its own with nothing revealed; `of` passes its own. */
	constructor(keys = new SvelteSet<string>(), place = '') {
		this.#keys = keys;
		this.#place = place;
	}

	/** Whether the media at `url` has been revealed here. */
	has(url: string): boolean {
		return this.#keys.has(this.#place + url);
	}

	/** Reveals the media at `url`, wherever it shows here. */
	reveal(url: string) {
		const key = this.#place + url;
		if (this.#keys.has(key)) return;
		if (this.#keys.size >= MAX_REVEALED) {
			const [oldest] = this.#keys;
			if (oldest !== undefined) this.#keys.delete(oldest);
		}
		this.#keys.add(key);
	}

	/** Hides the media at `url` again, wherever it shows here. */
	hide(url: string) {
		this.#keys.delete(this.#place + url);
	}

	/**
	 * The same for one item's media alone: what is revealed there is not revealed in another
	 * item with the same media, nor the other way round.
	 */
	of(item: string | number): RevealedMedia {
		return new RevealedMedia(this.#keys, `${this.#place}${item}\n`);
	}
}

const [getRevealed, setRevealed, hasRevealed] = createContext<RevealedMedia>();

/** For `WidgetHost`: what its widget reveals is the widget's own. */
export function provideRevealed(): RevealedMedia {
	return setRevealed(new RevealedMedia());
}

/**
 * For a feed row, as it is created: what its item's galleries reveal is that item's alone.
 * Does nothing outside a widget.
 */
export function provideRevealedOf(item: string | number): void {
	if (hasRevealed()) setRevealed(getRevealed().of(item));
}

/**
 * For a gallery, as it is created: what has been revealed where it is (its item, in its
 * widget). Outside a widget, what it reveals is its own.
 */
export function useRevealed(): RevealedMedia {
	return hasRevealed() ? getRevealed() : new RevealedMedia();
}

/**
 * Whether `item` is blurred until it is revealed: it is explicit and `blur` (the dashboard blurs
 * such media). A video of sound alone has no picture to blur.
 */
function veiled(item: FeedMedia, blur: boolean): boolean {
	return blur && item.explicit === true && !isAudio(item);
}

/** Whether `item` shows blurred: it is to be, and has not been `revealed` here. */
export function concealed(item: FeedMedia, blur: boolean, revealed: RevealedMedia): boolean {
	return veiled(item, blur) && !revealed.has(item.url);
}

/** Whether `item` shows only because it was `revealed` here: it can then be hidden again. */
export function hideable(item: FeedMedia, blur: boolean, revealed: RevealedMedia): boolean {
	return veiled(item, blur) && revealed.has(item.url);
}
