// How a widget's body tells its frame the state of its feed, for the frame's live light
// (`LiveLight`), and that it announced an arrival, which lights the frame (`tally.ts`). The
// body holds the feed's store; the frame is drawn by `WidgetHost`, which cannot read that
// store itself without taking part in how it is seeded.

import { getContext, hasContext, onDestroy, setContext } from 'svelte';

import type { FeedStatus } from '#lib/api/types.ts';
import type { LiveStore } from '#lib/feeds/live.svelte.ts';

const KEY = Symbol('widget-status');

type Read = () => FeedStatus | null | undefined;

export class WidgetStatus {
	#read = $state.raw<Read | null>(null);
	#arrivals = $state(0);

	/** How many arrivals the body has announced: the frame lights each time it grows. */
	get arrivals(): number {
		return this.#arrivals;
	}

	/** Lights the frame: the body announced an arrival. */
	announce(): void {
		this.#arrivals += 1;
	}

	/** The feed's status as the body reads it now; `null` before it is known or reported. */
	get current(): FeedStatus | null {
		return this.#read?.() ?? null;
	}

	/** Takes the body's way of reading the status. Returns a function that forgets it. */
	report(read: Read): () => void {
		this.#read = read;
		return () => {
			if (this.#read === read) this.#read = null;
		};
	}
}

/** For `WidgetHost`: the status its widget's body will report. */
export function provideWidgetStatus(): WidgetStatus {
	const status = new WidgetStatus();
	setContext(KEY, status);
	return status;
}

/**
 * For a widget's component, as it is created: tells the frame how to read the status of the
 * feed it shows (`() => store?.status`), until the component is destroyed. Does nothing
 * outside a frame.
 */
export function reportFeedStatus(read: Read): void {
	if (!hasContext(KEY)) return;
	onDestroy(getContext<WidgetStatus>(KEY).report(read));
}

/**
 * For a widget's component, as it is created: keeps the store of the feed it shows live while
 * the component shows it (`LiveStore.retain`), and has the frame's light show that feed's
 * state. `store` reads the store, `null` without a feed; when it gives another (the widget
 * switched feeds), that one is kept instead.
 */
export function keepLive(store: () => LiveStore | null): void {
	$effect(() => store()?.retain());
	reportFeedStatus(() => store()?.status);
}

/**
 * For a widget's component, as it is created: the function that lights its frame, to call
 * when it announces an arrival. It does nothing outside a frame.
 */
export function frameLighter(): () => void {
	if (!hasContext(KEY)) return () => {};
	const status = getContext<WidgetStatus>(KEY);
	return () => status.announce();
}
