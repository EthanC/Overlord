/** Height, in pixels, assumed for a row that has never been rendered. */
export const DEFAULT_ROW_ESTIMATE = 96;

export type ProximityListener = (entry: IntersectionObserverEntry) => void;

/**
 * Reports rows coming near a scroll container's viewport and moving away from it, so a list
 * renders only the rows a reader can reach soon. One observer serves every row of the list.
 * "Near" reaches `margin` beyond the viewport (1.5 viewport heights each way by default), so
 * a row renders before it scrolls into view.
 */
export class Proximity {
	readonly root: HTMLElement;
	#observer: IntersectionObserver;
	#listeners = new Map<Element, ProximityListener>();
	#heights = new RowHeights();

	constructor(root: HTMLElement, margin = '150% 0px') {
		this.root = root;
		this.#observer = new IntersectionObserver(
			(entries) => {
				for (const entry of entries) this.#listeners.get(entry.target)?.(entry);
			},
			{ root, rootMargin: margin }
		);
	}

	/**
	 * Calls `listener` whenever `element` comes near the viewport or leaves its vicinity
	 * (`entry.isIntersecting`), first right after it is observed. Returns the stop function.
	 */
	observe(element: Element, listener: ProximityListener): () => void {
		this.#listeners.set(element, listener);
		this.#observer.observe(element);
		return () => {
			this.#listeners.delete(element);
			this.#observer.unobserve(element);
		};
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
