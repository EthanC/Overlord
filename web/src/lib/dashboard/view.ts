// The window a page is rendered for. The server sees no window, and a feed must know how
// many rows fill its widget to render them (`widgets/feed/FeedWidget.svelte`): too few leave
// the widget's end empty until the page runs, and every row too many is built, sent, laid out
// and hydrated for nothing. So the page keeps its window's height in a cookie, and the server
// renders the next one for it.

/** The cookie holding the window's height, in CSS pixels. */
export const VIEW_HEIGHT_COOKIE = 'view_height';
const VIEW_HEIGHT_MAX_AGE = 60 * 60 * 24 * 365;

/** The height assumed for a browser that has not said (its first visit): a 1080p screen's. */
export const DEFAULT_VIEW_HEIGHT = 1080;
const MIN_VIEW_HEIGHT = 240;
const MAX_VIEW_HEIGHT = 4320;

/** What the first render, on the server and while the browser hydrates it, assumes of the window. */
export interface InitialView {
	/** The window's height, in CSS pixels. */
	height: number;
	/** Whether the widgets show as the phone's deck, each as tall as the window. */
	deck: boolean;
}

/**
 * The window's height as the browser last saved it (`saveViewHeight`), kept within sane
 * bounds; `DEFAULT_VIEW_HEIGHT` without one. `cookies` is a request's `Cookie` header.
 */
export function initialViewHeight(cookies: string): number {
	for (const pair of cookies.split(';')) {
		const [name, value] = pair.trim().split('=');
		if (name !== VIEW_HEIGHT_COOKIE) continue;
		const height = Number(value);
		if (!value || !Number.isFinite(height)) break;
		return Math.min(MAX_VIEW_HEIGHT, Math.max(MIN_VIEW_HEIGHT, Math.round(height)));
	}
	return DEFAULT_VIEW_HEIGHT;
}

/** Saves the window's height for the server's next render of the page. */
export function saveViewHeight(height: number): void {
	if (!(height > 0)) return;
	document.cookie = `${VIEW_HEIGHT_COOKIE}=${Math.round(height)}; path=/; max-age=${VIEW_HEIGHT_MAX_AGE}; samesite=lax`;
}
