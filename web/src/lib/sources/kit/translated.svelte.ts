// Which of its two texts a post that came with a translation (`FeedTranslation`) shows: the
// translation or the text as it was written. The dashboard's "Translate Posts" says which every
// post shows at first, and a post's button (`TranslateButton`) switches that post, its own text
// and its quoted posts' together. What was switched is kept per widget (`ShownTranslations`,
// which `WidgetHost` provides), by item: it holds when the feed row unmounts as it scrolls away,
// the feed's menu copies the text that shows (`PostMenu`), and another widget showing the same
// post is left as it was. It is kept in memory alone, so loading the page again forgets it, and
// so does changing the dashboard's setting, which every post then follows.

import { createContext, untrack } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';

import { getDashboard, hasDashboard } from '#lib/dashboard/store.svelte.ts';

/** Most posts remembered as switched; past it the oldest is forgotten (and shows as at first). */
export const MAX_SWITCHED = 2000;

/** Which text one post shows, and the way to change it. */
export interface PostTranslation {
	/** Whether the post's translations show in place of its texts. */
	readonly shown: boolean;
	/** Shows the other text. */
	toggle(): void;
}

/** Which text each post of one place (a widget) shows, by the feed item it is of. */
export class ShownTranslations {
	/** Whether posts show their translations at first. */
	#first: () => boolean;
	/** The items switched to the other text. */
	#switched = new SvelteSet<string | number>();
	/** What posts showed at first when those were switched: they count only while it holds. */
	#under = $state<boolean>();

	/** `first` says whether posts show their translations at first; they do without it. */
	constructor(first: () => boolean = () => true) {
		this.#first = first;
	}

	/** Whether the post of `item` shows its translations. */
	shows(item: string | number): boolean {
		const first = this.#first();
		return this.#under === first && this.#switched.has(item) ? !first : first;
	}

	/** Switches the post of `item` to its other text. */
	toggle(item: string | number) {
		const first = this.#first();
		if (this.#under !== first) {
			// Switched under the other setting: every post follows the new one.
			this.#switched.clear();
			this.#under = first;
		}
		if (this.#switched.delete(item)) return;
		if (this.#switched.size >= MAX_SWITCHED) {
			const [oldest] = this.#switched;
			if (oldest !== undefined) this.#switched.delete(oldest);
		}
		this.#switched.add(item);
	}

	/**
	 * Forgets what was switched under another setting than the one that holds now, so that it
	 * is not back when that setting is. For whoever watches the setting (`following`): until
	 * then such posts already show what every other does.
	 */
	settle() {
		if (this.#under === undefined || this.#under === this.#first()) return;
		this.#switched.clear();
		this.#under = undefined;
	}

	/** The same for the post of `item` alone. */
	of(item: string | number): PostTranslation {
		const shows = () => this.shows(item);
		return {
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
 * Posts" says what shows at first (translations, without a dashboard), and every post follows
 * it again when it changes. For a component, as it is created.
 */
function following(): ShownTranslations {
	const dashboard = hasDashboard() ? getDashboard() : null;
	const first = () => dashboard?.translatePosts ?? true;
	const shown = new ShownTranslations(first);
	$effect(() => {
		first();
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
 * shows there. Outside a widget, every post shows what the dashboard shows at first.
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
