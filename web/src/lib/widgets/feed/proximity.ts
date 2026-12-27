/** Height, in pixels, assumed for a row that has never been rendered. */
export const DEFAULT_ROW_ESTIMATE = 96;

export type ProximityListener = (entry: IntersectionObserverEntry) => void;

/** How far beyond the viewport a row is near it: it renders before it scrolls into view. */
const NEAR = '150% 0px';
/**
 * How far beyond the viewport a row is drawn: the browser scrolls before the page is told, so
 * with less a fast scroll would show rows empty for a frame or two.
 */
const DRAWN = '25% 0px';

/**
 * Reports rows coming near a scroll container's viewport and moving away from it, so a list
 * renders only the rows a reader can reach soon (`observe`) and draws only those in view
 * (`observeDrawn`). One observer of each kind serves every row of the list.
 */
export class Proximity {
	readonly root: HTMLElement;
	#near: Rows;
	#drawn: Rows;
	#heights = new RowHeights();

	constructor(root: HTMLElement) {
		this.root = root;
		this.#near = new Rows(root, NEAR);
		this.#drawn = new Rows(root, DRAWN);
	}

	/**
	 * Calls `listener` whenever `element` comes near the viewport or leaves its vicinity
	 * (`entry.isIntersecting`), first right after it is observed. Returns the stop function.
	 */
	observe(element: Element, listener: ProximityListener): () => void {
		return this.#near.observe(element, listener);
	}

	/** Likewise, whenever `element` comes into view (or is about to) or has left it. */
	observeDrawn(element: Element, listener: ProximityListener): () => void {
		return this.#drawn.observe(element, listener);
	}

	/** Records the rendered height of a row, refining `estimate`. */
	measured(height: number): void {
		this.#heights.add(height);
	}

	/** The height to reserve for a row that has not rendered yet. */
	get estimate(): number {
		return this.#heights.average;
	}

	disconnect(): void {
		this.#near.disconnect();
		this.#drawn.disconnect();
	}
}

/** The rows of a list within `margin` of its viewport, each told of its own coming and going. */
class Rows {
	#observer: IntersectionObserver;
	#listeners = new Map<Element, ProximityListener>();

	constructor(root: HTMLElement, margin: string) {
		this.#observer = new IntersectionObserver(
			(entries) => {
				for (const entry of entries) this.#listeners.get(entry.target)?.(entry);
			},
			{ root, rootMargin: margin }
		);
	}

	observe(element: Element, listener: ProximityListener): () => void {
		this.#listeners.set(element, listener);
		this.#observer.observe(element);
		return () => {
			this.#listeners.delete(element);
			this.#observer.unobserve(element);
		};
	}

	disconnect(): void {
		this.#observer.disconnect();
		this.#listeners.clear();
	}
}

/** Running average of row heights. */
export class RowHeights {
	#total = 0;
	#count = 0;

	add(height: number): void {
		if (!(height > 0)) return;
		this.#total += height;
		this.#count += 1;
	}

	/** The average height, rounded to a pixel; `DEFAULT_ROW_ESTIMATE` before any. */
	get average(): number {
		return this.#count === 0 ? DEFAULT_ROW_ESTIMATE : Math.round(this.#total / this.#count);
	}
}
