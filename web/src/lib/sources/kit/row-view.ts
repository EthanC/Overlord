// What a feed's row tells the post it shows about being seen.

import { createContext } from 'svelte';

/** Where a post stands in the view of its widget. */
export interface RowView {
	/** Whether the row is drawn: in view, or about to be. Nothing in it moves while it is not. */
	readonly drawn: boolean;
	/** Whether the post's likes have been in view here since the page loaded. */
	seen: boolean;
}

const [getRowView, setRowView, hasRowView] = createContext<RowView>();

/**
 * For a feed row, as it is created. The row outlives its content, which comes and goes as the
 * feed is scrolled, so a post is seen for the first time once.
 */
export function provideRowView(drawn: () => boolean): void {
	setRowView({
		get drawn() {
			return drawn();
		},
		seen: false
	});
}

/** For what a post shows, as it is created. Outside a feed row, one of its own that is drawn. */
export function useRowView(): RowView {
	return hasRowView() ? getRowView() : { drawn: true, seen: false };
}
