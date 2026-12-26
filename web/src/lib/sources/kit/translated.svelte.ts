// Which of its two texts a post that came with a translation (`FeedTranslation`) shows: the
// translation or the text as it was written. While the dashboard's "Translate Posts" is on, every
// post shows its translation at first, and its button (`TranslateButton`) switches that post, its
// own text and its quoted posts' together. Off, posts show as written and have no button. What was switched is kept per widget (`ShownTranslations`,
// which `WidgetHost` provides), by item: it holds when the feed row unmounts as it scrolls away,
// the feed's menu copies the text that shows (`PostMenu`), and another widget showing the same
// post is left as it was. It is kept in memory alone, so loading the page again forgets it, and
// so does turning the dashboard's setting off.

import { createContext, untrack } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';

import { getDashboard, hasDashboard } from '#lib/dashboard/store.svelte.ts';

/** Most posts remembered as switched; past it the oldest is forgotten (and shows as at first). */
export const MAX_SWITCHED = 2000;

/** Which text one post shows, and the way to change it. */
export interface PostTranslation {
	/** Whether there is a choice: while the dashboard translates posts. */
	readonly offered: boolean;
	/** Whether the post's translations show in place of its texts. */
	readonly shown: boolean;
	/** Shows the other text. */
	toggle(): void;
}

/** Which text each post of one place (a widget) shows, by the feed item it is of. */
export class ShownTranslations {
	/** Whether posts are translated. */
	#on: () => boolean;
	/** The items switched to their texts as written. */
	#switched = new SvelteSet<string | number>();

	/** `on` says whether posts are translated; they are without it. */
	constructor(on: () => boolean = () => true) {
		this.#on = on;
	}

	/** Whether a post can be switched: not while posts are not translated. */
	get offered(): boolean {
		return this.#on();
	}

	/** Whether the post of `item` shows its translations. */
	shows(item: string | number): boolean {
		return this.#on() && !this.#switched.has(item);
	}

	/** Switches the post of `item` to its other text, while posts are translated. */
	toggle(item: string | number) {
		if (!this.#on()) return;
		if (this.#switched.delete(item)) return;
		if (this.#switched.size >= MAX_SWITCHED) {
			const [oldest] = this.#switched;
			if (oldest !== undefined) this.#switched.delete(oldest);
		}
		this.#switched.add(item);
	}

	/**
	 * Forgets what was switched once posts are not translated, so that every post shows its
	 * translation when they are again. For whoever watches the setting (`following`).
	 */
	settle() {
		if (!this.#on()) this.#switched.clear();
	}

	/** The same for the post of `item` alone. */
	of(item: string | number): PostTranslation {
		const shows = () => this.shows(item);
		const offered = () => this.offered;
		return {
			get offered() {
				return offered();
			},
			get shown() {
				return shows();
			},
			toggle: () => this.toggle(item)
		};
	}
}

const [getShown, setShown, hasShown] = createContext<ShownTranslations>();
const [getPost, setPost, hasPost] = createContext<PostTranslation>();

/**
 * Which text each post shows in a place of its own, on the dashboard around: its "Translate
 * Posts" says whether translations show at all (they do without a dashboard). For a component, as it is created.
 */
function following(): ShownTranslations {
	const dashboard = hasDashboard() ? getDashboard() : null;
	const on = () => dashboard?.translatePosts ?? true;
	const shown = new ShownTranslations(on);
	$effect(() => {
		on();
		untrack(() => shown.settle());
	});
	return shown;
}

/** For `WidgetHost`: which texts its widget's posts show is the widget's own. */
export function provideTranslations(): ShownTranslations {
	return setShown(following());
}

/**
 * For what acts on any post of a widget (the feed's menu), as it is created: which text each
 * shows there. Outside a widget, every post shows what the dashboard says.
 */
export function useTranslations(): ShownTranslations {
	return hasShown() ? getShown() : following();
}

/**
 * For a feed row, as it is created: the post inside it shows what its item was switched to.
 * Does nothing outside a widget.
 */
export function provideTranslationOf(item: string | number): void {
	if (hasShown()) setPost(getShown().of(item));
}

/**
 * For a post, or a part of one, as it is created: which text the post shows. Outside a feed
 * row it is the caller's own, which what is rendered inside the caller shares.
 */
export function useTranslation(): PostTranslation {
	return hasPost() ? getPost() : setPost(following().of(0));
}
