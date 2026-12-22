// The dashboard grid's cells: how many rows it has, and how many columns a screen shows.
//
// A dashboard has no width of its own. Its widgets' layouts are in cells, counted from the
// left, and each screen shows as many columns of them as it has room for, at about the same
// size in pixels on every screen. So a widget is about as wide on a 1080p screen as on a
// 2160p one, and the larger screen has room for more of them side by side.

import type { GridDimensions } from './constants';

/**
 * Rows of the grid, on every screen. The desktop grid always fills the window's height, so
 * row height follows the window: a widget of all 24 rows is as tall as the window everywhere.
 * Must match `GRID_ROWS` in `server/src/models.rs`, where a test checks it.
 */
export const GRID_ROWS = 24;

/**
 * The most columns a widget's layout may reach: 16 slots, more than any screen shows. Only a
 * bound on what is stored. Must match `GRID_MAX_COLUMNS` in `server/src/models.rs`, where a
 * test checks it.
 */
export const MAX_COLUMNS = 192;

/** The whole grid a layout may lie in, whatever the screen shows of it. */
export const GRID_BOUNDS: GridDimensions = { columns: MAX_COLUMNS, rows: GRID_ROWS };

/**
 * Columns of a slot: the width of a widget at its default size (`defaultSize.w` of the feed
 * and the list). A screen shows a whole number of slots, so its columns are a multiple of 12
 * and always split evenly into 2, 3, 4 or 6 widgets, and into as many as it has slots.
 */
export const CELLS_PER_SLOT = 12;

/**
 * The width of a slot in pixels, sidebar included, before it is stretched or squeezed to fill
 * the screen: a quarter of a 1080p screen. A screen shows as many slots as come nearest to
 * this width (466 to 541 px each on common screens).
 */
export const SLOT_WIDTH = 480;

/** The fewest slots a screen shows, however narrow it is. */
export const MIN_SLOTS = 2;

/** Columns of a screen whose width is not known (as on the server): a 1080p screen's. */
export const DEFAULT_SCREEN_COLUMNS = 48;

/**
 * How many slots a screen `width` pixels wide shows: 4 on a 1080p screen, 5 on a 1440p one,
 * 8 on a 2160p one.
 */
export function screenSlots(width: number): number {
	const slots = Math.round(width / SLOT_WIDTH);
	return Math.min(MAX_COLUMNS / CELLS_PER_SLOT, Math.max(MIN_SLOTS, slots));
}

/**
 * How many columns of the grid a screen `width` pixels wide shows (48, 60 and 96 on 1080p,
 * 1440p and 2160p screens). `width` is the screen's, or the window's when that is wider (a
 * page zoomed out).
 *
 * The inline script in `app.html` computes the same before the page is drawn, for the CSS
 * that lays the grid out (`--screen-columns`); `screen.test.ts` runs it against this.
 */
export function screenColumns(width: number): number {
	return screenSlots(width) * CELLS_PER_SLOT;
}

/**
 * The columns shown by the screen the page is on, as `Grid.svelte` and `app.html` count them;
 * a 1080p screen's where there is none (on the server).
 */
export function currentScreenColumns(): number {
	if (typeof window === 'undefined') return DEFAULT_SCREEN_COLUMNS;
	return screenColumns(Math.max(window.screen.availWidth, window.innerWidth));
}
