import type { GridLayout } from '#lib/api/types.ts';
import type { GridDimensions } from './constants';

export function overlaps(a: GridLayout, b: GridLayout): boolean {
	return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

/**
 * Whether `layout` lies inside `grid`. With `GRID_BOUNDS` (`screen.ts`), whether the server
 * accepts it (mirrors `GridLayout::validate` in `server/src/models.rs`).
 */
export function isValidLayout({ x, y, w, h }: GridLayout, grid: GridDimensions): boolean {
	return (
		[x, y, w, h].every(Number.isInteger) &&
		x >= 0 &&
		y >= 0 &&
		w >= 1 &&
		h >= 1 &&
		x + w <= grid.columns &&
		y + h <= grid.rows
	);
}

export function sameLayout(a: GridLayout, b: GridLayout): boolean {
	return a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;
}

/**
 * First free position (top-to-bottom, left-to-right) for a `w`x`h` widget, or
 * `null` when the grid has no room for it.
 */
export function findFreeSlot(
	occupied: readonly GridLayout[],
	w: number,
	h: number,
	columns: number,
	rows: number
): GridLayout | null {
	const width = Math.min(Math.max(1, w), columns);
	const height = Math.min(Math.max(1, h), rows);
	for (let y = 0; y + height <= rows; y++) {
		for (let x = 0; x + width <= columns; x++) {
			const candidate = { x, y, w: width, h: height };
			if (!occupied.some((l) => overlaps(l, candidate))) return candidate;
		}
	}
	return null;
}

/** A grid cell, in columns and rows from the top left. */
export interface Cell {
	x: number;
	y: number;
}

/** Cells picked on the grid for a new widget, handed to the grid's add menu. */
export interface AddRequest {
	area: GridLayout;
	/** Columns a widget may reach from the left without widening the dashboard. */
	columns: number;
	/** An element covering `area`, for the menu to open beside. */
	anchor: HTMLElement;
	/** Call once the menu has closed: removes the outline around `area`. */
	close: () => void;
}

/** A widget size, in columns and rows. */
export interface Size {
	w: number;
	h: number;
}

/**
 * A free position for a widget of `size` that covers `cell`: with the cell as its
 * top-left corner when that fits, else shifted up and to the left. `null` when no
 * such position is free.
 */
export function slotCovering(
	occupied: readonly GridLayout[],
	cell: Cell,
	size: Size,
	columns: number,
	rows: number
): GridLayout | null {
	const w = Math.min(Math.max(1, size.w), columns);
	const h = Math.min(Math.max(1, size.h), rows);
	for (let dy = 0; dy < h; dy++) {
		for (let dx = 0; dx < w; dx++) {
			const candidate = { x: cell.x - dx, y: cell.y - dy, w, h };
			const inside =
				candidate.x >= 0 &&
				candidate.y >= 0 &&
				candidate.x + w <= columns &&
				candidate.y + h <= rows;
			if (inside && !occupied.some((l) => overlaps(l, candidate))) return candidate;
		}
	}
	return null;
}

/**
 * How many columns, from the left, a new widget may reach without widening the
 * dashboard: those in view, or `used` (the right edge of the rightmost widget) if that is
 * further. In view are the columns that fit in the visible `viewportWidth` (less the grid's
 * `margin` on each side), of the `columns` the screen shows across `layoutWidth` pixels.
 */
export function reachableColumns(
	viewportWidth: number,
	layoutWidth: number,
	margin: number,
	used: number,
	columns: number
): number {
	if (layoutWidth <= 0) return Math.max(used, columns);
	// The epsilon keeps a column that exactly fits from being lost to rounding.
	const visible = Math.floor(((viewportWidth - 2 * margin) * columns) / layoutWidth + 1e-6);
	return Math.max(used, Math.min(columns, Math.max(1, visible)));
}

/**
 * The cell under a pointer at (`x`, `y`), in fractional cell units. It sticks to
 * `current` until the pointer is `stickiness` of a cell beyond it, so a diagonal move
 * across a corner goes straight to the diagonal cell instead of clipping a neighbour.
 */
export function cellUnderPointer(
	x: number,
	y: number,
	current: Cell | null,
	stickiness = 0.25
): Cell {
	if (
		current &&
		x >= current.x - stickiness &&
		x < current.x + 1 + stickiness &&
		y >= current.y - stickiness &&
		y < current.y + 1 + stickiness
	) {
		return current;
	}
	return { x: Math.floor(x), y: Math.floor(y) };
}

/** The rectangle of cells spanning `a` and `b`, two opposite corners in either order. */
export function spanning(a: Cell, b: Cell): GridLayout {
	return {
		x: Math.min(a.x, b.x),
		y: Math.min(a.y, b.y),
		w: Math.abs(a.x - b.x) + 1,
		h: Math.abs(a.y - b.y) + 1
	};
}

/** Whether any of `occupied` covers `cell`. */
export function isOccupied(occupied: readonly GridLayout[], cell: Cell): boolean {
	return occupied.some((l) => overlaps(l, { ...cell, w: 1, h: 1 }));
}

/** Reading order used by the mobile deck. */
export function byPosition(a: { layout: GridLayout }, b: { layout: GridLayout }): number {
	return a.layout.y - b.layout.y || a.layout.x - b.layout.x;
}

/** A widget's place on the grid and the smallest size it may have. */
export interface SizedLayout {
	id: string;
	layout: GridLayout;
	minSize: Size;
}

/**
 * Grows every widget smaller than its `minSize` (capped at the grid) to that size, in reading
 * order: in place where that is free, else shifted up and to the left as little as needed
 * (`slotCovering` its top-left cell), else in the first free slot. Only widgets already at
 * their final size count as taken, so a widget grows over a smaller neighbour, which then
 * moves. Returns every widget's layout by id (unchanged ones too), or `null` when a grown
 * widget finds no room.
 */
export function fitMinSizes(
	items: readonly SizedLayout[],
	grid: GridDimensions
): Map<string, GridLayout> | null {
	const sizeOf = (item: SizedLayout) => ({
		w: Math.min(grid.columns, Math.max(item.layout.w, item.minSize.w)),
		h: Math.min(grid.rows, Math.max(item.layout.h, item.minSize.h))
	});
	const growing = new Set(
		items.filter((item) => {
			const { w, h } = sizeOf(item);
			return w !== item.layout.w || h !== item.layout.h;
		})
	);
	const layouts = new Map(items.map((item) => [item.id, item.layout]));
	for (const item of items.filter((i) => growing.has(i)).toSorted(byPosition)) {
		growing.delete(item);
		const { w, h } = sizeOf(item);
		const taken = items
			.filter((other) => other !== item && !growing.has(other))
			.map((other) => layouts.get(other.id) ?? other.layout);
		const layout =
			slotCovering(taken, item.layout, { w, h }, grid.columns, grid.rows) ??
			findFreeSlot(taken, w, h, grid.columns, grid.rows);
		if (!layout) return null;
		layouts.set(item.id, layout);
	}
	return layouts;
}
