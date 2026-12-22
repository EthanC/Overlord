import { createContext } from 'svelte';

/** A widget's page of the phone's deck (`MobileDeck`), as the widget on it sees it. */
export interface DeckPage {
	/**
	 * Whether the page has been shown, or been next to the one shown. A phone shows one
	 * widget at a time: a widget whose content is costly to render (a feed's rows) leaves it
	 * out until then, so opening the dashboard costs what its first widgets do, not all of them.
	 */
	readonly reached: boolean;
}

/** The deck page a widget is on; there is none (`hasDeckPage`) on the desktop grid. */
export const [getDeckPage, setDeckPage, hasDeckPage] = createContext<DeckPage>();
