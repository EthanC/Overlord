import { describe, expect, it } from 'vitest';

import {
	cellUnderPointer,
	findFreeSlot,
	fitMinSizes,
	isOccupied,
	isValidLayout,
	overlaps,
	reachableColumns,
	slotCovering,
	spanning
} from './layout';
import { GRID_BOUNDS } from './screen';

describe('overlaps', () => {
	it('detects intersecting rectangles only', () => {
		expect(overlaps({ x: 0, y: 0, w: 2, h: 2 }, { x: 1, y: 1, w: 2, h: 2 })).toBe(true);
		expect(overlaps({ x: 0, y: 0, w: 2, h: 2 }, { x: 2, y: 0, w: 2, h: 2 })).toBe(false);
	});
});

describe('findFreeSlot', () => {
	it('starts at the origin on an empty grid', () => {
		expect(findFreeSlot([], 6, 4, 24, 24)).toEqual({ x: 0, y: 0, w: 6, h: 4 });
	});

	it('fills the first gap to the right', () => {
		expect(findFreeSlot([{ x: 0, y: 0, w: 6, h: 10 }], 6, 4, 24, 24)).toEqual({
			x: 6,
			y: 0,
			w: 6,
			h: 4
		});
	});

	it('goes below when a row is full', () => {
		const row = [
			{ x: 0, y: 0, w: 12, h: 4 },
			{ x: 12, y: 0, w: 12, h: 4 }
		];
		expect(findFreeSlot(row, 6, 4, 24, 24)).toEqual({ x: 0, y: 4, w: 6, h: 4 });
	});

	it('clamps widgets larger than the grid', () => {
		expect(findFreeSlot([], 40, 4, 24, 24)).toEqual({ x: 0, y: 0, w: 24, h: 4 });
		expect(findFreeSlot([], 4, 40, 24, 24)).toEqual({ x: 0, y: 0, w: 4, h: 24 });
	});

	it('returns null when the grid has no room', () => {
		const full = [{ x: 0, y: 0, w: 24, h: 20 }];
		expect(findFreeSlot(full, 6, 4, 24, 24)).toEqual({ x: 0, y: 20, w: 6, h: 4 });
		expect(findFreeSlot(full, 6, 5, 24, 24)).toBeNull();
	});
});

describe('isValidLayout', () => {
	const { columns, rows } = GRID_BOUNDS;

	it('accepts what the server accepts', () => {
		expect(isValidLayout({ x: 0, y: 0, w: columns, h: 1 }, GRID_BOUNDS)).toBe(true);
		expect(isValidLayout({ x: 0, y: 0, w: 1, h: rows }, GRID_BOUNDS)).toBe(true);
		expect(isValidLayout({ x: columns - 1, y: rows - 1, w: 1, h: 1 }, GRID_BOUNDS)).toBe(true);
	});

	it('rejects what the server rejects', () => {
		const invalid = [
			{ x: -1, y: 0, w: 1, h: 1 },
			{ x: 0, y: 0, w: 0, h: 1 },
			{ x: columns, y: 0, w: 1, h: 1 },
			{ x: 0, y: 0, w: columns + 1, h: 1 },
			{ x: 0, y: rows, w: 1, h: 1 },
			{ x: 0, y: 1, w: 1, h: rows },
			{ x: 0, y: 0, w: 1, h: rows + 1 },
			{ x: 0.5, y: 0, w: 1, h: 1 }
		];
		expect(invalid.filter((layout) => isValidLayout(layout, GRID_BOUNDS))).toEqual([]);
	});

	it('checks against the given grid', () => {
		const wide = { x: 24, y: 0, w: 12, h: 4 };
		expect(isValidLayout(wide, { columns: 24, rows: 24 })).toBe(false);
		expect(isValidLayout(wide, { columns: 36, rows: 24 })).toBe(true);
	});
});

const size = (w: number, h: number) => ({ w, h });

describe('slotCovering', () => {
	it('puts the widget at the cell when it fits', () => {
		expect(slotCovering([], { x: 3, y: 2 }, size(6, 4), 24, 24)).toEqual({
			x: 3,
			y: 2,
			w: 6,
			h: 4
		});
	});

	it('shifts up and left to stay inside the grid', () => {
		expect(slotCovering([], { x: 23, y: 23 }, size(6, 4), 24, 24)).toEqual({
			x: 18,
			y: 20,
			w: 6,
			h: 4
		});
	});

	it('shifts left past a neighbour on the right', () => {
		const right = [{ x: 6, y: 0, w: 6, h: 24 }];
		expect(slotCovering(right, { x: 4, y: 0 }, size(4, 4), 24, 24)).toEqual({
			x: 2,
			y: 0,
			w: 4,
			h: 4
		});
	});

	it('stays within the given columns', () => {
		expect(slotCovering([], { x: 9, y: 0 }, size(3, 6), 10, 24)).toEqual({
			x: 7,
			y: 0,
			w: 3,
			h: 6
		});
	});

	it('returns null when no position covering the cell is free', () => {
		const around = [
			{ x: 0, y: 0, w: 5, h: 24 },
			{ x: 6, y: 0, w: 18, h: 24 }
		];
		expect(slotCovering(around, { x: 5, y: 3 }, size(2, 2), 24, 24)).toBeNull();
	});
});

describe('reachableColumns', () => {
	it('counts the columns that fit in the visible width', () => {
		expect(reachableColumns(1000, 2400, 0, 4, 24)).toBe(10);
		expect(reachableColumns(1040, 2400, 20, 4, 24)).toBe(10);
		expect(reachableColumns(1099, 2400, 0, 4, 24)).toBe(10);
	});

	it('reaches as far as the rightmost widget', () => {
		expect(reachableColumns(1000, 2400, 0, 14, 24)).toBe(14);
	});

	it('allows every column the screen shows when all of them are visible', () => {
		expect(reachableColumns(3000, 2400, 8, 4, 24)).toBe(24);
		expect(reachableColumns(Infinity, 2400, 8, 4, 24)).toBe(24);
	});

	it('reaches a widget beyond the columns the screen shows', () => {
		// Placed on a wider screen: the grid scrolls there.
		expect(reachableColumns(2400, 2400, 0, 60, 48)).toBe(60);
		expect(reachableColumns(1000, 2400, 0, 60, 48)).toBe(60);
	});
});

describe('spanning', () => {
	it('spans two corners in either order', () => {
		expect(spanning({ x: 2, y: 3 }, { x: 5, y: 4 })).toEqual({ x: 2, y: 3, w: 4, h: 2 });
		expect(spanning({ x: 5, y: 4 }, { x: 2, y: 3 })).toEqual({ x: 2, y: 3, w: 4, h: 2 });
		expect(spanning({ x: 5, y: 1 }, { x: 2, y: 3 })).toEqual({ x: 2, y: 1, w: 4, h: 3 });
		expect(spanning({ x: 1, y: 1 }, { x: 1, y: 1 })).toEqual({ x: 1, y: 1, w: 1, h: 1 });
	});
});

describe('isOccupied', () => {
	it('checks whether a widget covers the cell', () => {
		const widget = [{ x: 2, y: 2, w: 3, h: 3 }];
		expect(isOccupied(widget, { x: 4, y: 4 })).toBe(true);
		expect(isOccupied(widget, { x: 5, y: 4 })).toBe(false);
	});
});

describe('cellUnderPointer', () => {
	it('floors the position without a current cell', () => {
		expect(cellUnderPointer(3.7, 1.2, null)).toEqual({ x: 3, y: 1 });
	});

	it('keeps the current cell until the pointer is well into another', () => {
		const current = { x: 3, y: 1 };
		expect(cellUnderPointer(4.2, 1.5, current)).toBe(current);
		expect(cellUnderPointer(4.3, 1.5, current)).toEqual({ x: 4, y: 1 });
	});

	it('crosses a corner straight to the diagonal cell', () => {
		const current = { x: 3, y: 1 };
		// Just past the corner on both axes: never the cell beside or below.
		expect(cellUnderPointer(4.1, 2.1, current)).toBe(current);
		expect(cellUnderPointer(4.3, 2.3, current)).toEqual({ x: 4, y: 2 });
	});
});

const item = (id: string, layout: { x: number; y: number; w: number; h: number }) => ({
	id,
	layout,
	minSize: size(4, 6)
});

describe('fitMinSizes', () => {
	const grid = { columns: 24, rows: 24 };

	it('leaves widgets at or above their minimum size alone', () => {
		const items = [item('a', { x: 0, y: 0, w: 4, h: 6 }), item('b', { x: 4, y: 0, w: 8, h: 8 })];
		expect(fitMinSizes(items, grid)).toEqual(
			new Map([
				['a', { x: 0, y: 0, w: 4, h: 6 }],
				['b', { x: 4, y: 0, w: 8, h: 8 }]
			])
		);
	});

	it('grows a widget in place when there is room', () => {
		const fitted = fitMinSizes([item('a', { x: 2, y: 2, w: 2, h: 3 })], grid);
		expect(fitted?.get('a')).toEqual({ x: 2, y: 2, w: 4, h: 6 });
	});

	it('shifts a grown widget left and up when it would cover a neighbour or the edge', () => {
		const fitted = fitMinSizes(
			[item('a', { x: 4, y: 0, w: 2, h: 6 }), item('b', { x: 6, y: 0, w: 4, h: 6 })],
			grid
		);
		expect(fitted?.get('a')).toEqual({ x: 2, y: 0, w: 4, h: 6 });
		expect(fitted?.get('b')).toEqual({ x: 6, y: 0, w: 4, h: 6 });
		expect(fitMinSizes([item('a', { x: 22, y: 20, w: 2, h: 4 })], grid)?.get('a')).toEqual({
			x: 20,
			y: 18,
			w: 4,
			h: 6
		});
	});

	it('moves a widget that cannot grow where it is to the first free slot', () => {
		const fitted = fitMinSizes(
			[
				item('a', { x: 0, y: 0, w: 4, h: 6 }),
				item('b', { x: 4, y: 0, w: 2, h: 6 }),
				item('c', { x: 6, y: 0, w: 4, h: 6 })
			],
			grid
		);
		expect(fitted?.get('b')).toEqual({ x: 10, y: 0, w: 4, h: 6 });
	});

	it('returns null when a grown widget finds no room', () => {
		const items = Array.from({ length: 12 }, (_, i) =>
			item(String(i), { x: 2 * i, y: 0, w: 2, h: 24 })
		);
		expect(fitMinSizes(items, grid)).toBeNull();
	});

	it('caps the minimum size at the grid', () => {
		const fitted = fitMinSizes(
			[{ id: 'a', layout: { x: 0, y: 0, w: 1, h: 1 }, minSize: size(40, 40) }],
			grid
		);
		expect(fitted?.get('a')).toEqual({ x: 0, y: 0, w: 24, h: 24 });
	});
});
