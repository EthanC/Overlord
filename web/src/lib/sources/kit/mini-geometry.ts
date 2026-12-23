// Where the mini player (`MiniPlayer.svelte`) sits in the window and how large it is. Pure, so
// it is unit-tested. The player is kept as a `MiniBox`: the window's corner nearest to it, how
// far it is from that corner's edges and how long its longer side is. So it stays by its corner
// when the window is resized, `place` puts it back inside a window too small for where it was,
// and a tall video is no larger than a wide one.

import type { Size } from './zoom';

/** A corner of the window, or of the player: top or bottom, then left or right. */
export type Corner = 'tl' | 'tr' | 'bl' | 'br';

const CORNERS: readonly Corner[] = ['tl', 'tr', 'bl', 'br'];

/** The player's place in the window, in pixels from its top left. */
export interface Rect extends Size {
	x: number;
	y: number;
}

/**
 * Where the player is kept: by `corner`, `dx` and `dy` from its edges, its longer side `size`
 * long (the width of a wide picture and of a bar, the height of a tall picture).
 */
export interface MiniBox {
	corner: Corner;
	dx: number;
	dy: number;
	size: number;
}

/**
 * What decides the player's height: the aspect (width / height) of the picture it shows, or
 * the fixed height of the bar that sound alone plays in.
 */
export type MiniShape = { aspect: number } | { height: number };

/** How far from the window's edges the player first sits, in pixels. */
export const EDGE_PX = 16;
/** How long its longer side first is. */
export const DEFAULT_SIZE = 360;
/** The narrowest a picture is. */
export const MIN_WIDTH = 200;
/** A bar's height, and the widths it stays within. */
export const BAR_HEIGHT = 48;
export const BAR_MIN_WIDTH = 240;
export const BAR_MAX_WIDTH = 560;
/** The share of the window's width and height it grows to at most. */
export const MAX_SHARE = 0.8;
/** How far an arrow key moves or resizes it, in pixels. */
export const STEP_PX = 16;
/** The aspects a picture is shown at: one beyond them is shown whole within the nearest. */
export const ASPECT_RANGE = { min: 1 / 2, max: 3 } as const;

export const DEFAULT_BOX: MiniBox = {
	corner: 'br',
	dx: EDGE_PX,
	dy: EDGE_PX,
	size: DEFAULT_SIZE
};

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

const isBar = (shape: MiniShape): shape is { height: number } => 'height' in shape;

const heightAt = (width: number, shape: MiniShape) =>
	isBar(shape) ? shape.height : width / shape.aspect;

/** How wide a player whose longer side is `size` long is. */
const widthOf = (size: number, shape: MiniShape) =>
	isBar(shape) || shape.aspect >= 1 ? size : size * shape.aspect;

/**
 * The shape of the player for what it shows: a bar for sound alone, else the picture's own
 * aspect (16:9 without a size), within `ASPECT_RANGE`.
 */
export function miniShape(media: { audio?: boolean; width?: number; height?: number }): MiniShape {
	if (media.audio) return { height: BAR_HEIGHT };
	const { width, height } = media;
	const aspect = width && height && width > 0 && height > 0 ? width / height : 16 / 9;
	return { aspect: clamp(aspect, ASPECT_RANGE.min, ASPECT_RANGE.max) };
}

/** The narrowest and the widest the player is in `viewport`. A small window has one width. */
export function widthRange(viewport: Size, shape: MiniShape): { min: number; max: number } {
	const room = viewport.width * MAX_SHARE;
	const max = Math.max(
		1,
		isBar(shape)
			? Math.min(room, BAR_MAX_WIDTH)
			: Math.min(room, viewport.height * MAX_SHARE * shape.aspect)
	);
	return { min: Math.min(isBar(shape) ? BAR_MIN_WIDTH : MIN_WIDTH, max), max };
}

/** Where something `length` long that starts at `at` starts to lie within `room`. */
const within = (at: number, length: number, room: number) =>
	Math.max(0, Math.min(at, room - length));

/** `rect` moved as little as needed to lie within `viewport`; at its top left, if it is larger. */
export function contain(rect: Rect, viewport: Size): Rect {
	return {
		...rect,
		x: within(rect.x, rect.width, viewport.width),
		y: within(rect.y, rect.height, viewport.height)
	};
}

/** Where `box` puts the player in `viewport`, at a size the window and its shape allow. */
export function place(box: MiniBox, viewport: Size, shape: MiniShape): Rect {
	const { min, max } = widthRange(viewport, shape);
	const width = Math.round(clamp(widthOf(box.size, shape), min, max));
	const height = heightAt(width, shape);
	const x = box.corner.endsWith('l') ? box.dx : viewport.width - box.dx - width;
	const y = box.corner.startsWith('t') ? box.dy : viewport.height - box.dy - height;
	return contain({ x, y, width, height }, viewport);
}

/** The box that keeps `rect` where it is in `viewport`: by the corner its centre is nearest to. */
export function anchor(rect: Rect, viewport: Size): MiniBox {
	const left = rect.x + rect.width / 2 <= viewport.width / 2;
	const top = rect.y + rect.height / 2 <= viewport.height / 2;
	return {
		corner: `${top ? 't' : 'b'}${left ? 'l' : 'r'}` as Corner,
		dx: Math.max(0, Math.round(left ? rect.x : viewport.width - rect.x - rect.width)),
		dy: Math.max(0, Math.round(top ? rect.y : viewport.height - rect.y - rect.height)),
		size: Math.max(rect.width, rect.height)
	};
}

/** `rect` moved by (`dx`, `dy`), kept within `viewport`. */
export function move(rect: Rect, dx: number, dy: number, viewport: Size): Rect {
	return contain({ ...rect, x: rect.x + dx, y: rect.y + dy }, viewport);
}

/**
 * `rect` resized by its `handle` corner moved by (`dx`, `dy`). The opposite corner stays where
 * it is, the shape is kept (a picture follows the pointer along whichever axis it went further;
 * a bar only gets wider or narrower), and it stays within the widths allowed and the window.
 */
export function resize(
	rect: Rect,
	handle: Corner,
	dx: number,
	dy: number,
	viewport: Size,
	shape: MiniShape
): Rect {
	const right = handle.endsWith('r');
	const bottom = handle.startsWith('b');
	const { min, max } = widthRange(viewport, shape);
	// The corner that stays, and the room from it to the edges the handle moves toward.
	const fixedX = right ? rect.x : rect.x + rect.width;
	const fixedY = bottom ? rect.y : rect.y + rect.height;
	const roomX = right ? viewport.width - fixedX : fixedX;
	const roomY = bottom ? viewport.height - fixedY : fixedY;
	const byX = rect.width + (right ? dx : -dx);
	let wanted = byX;
	let most = Math.min(max, roomX);
	if (!isBar(shape)) {
		const byY = (rect.height + (bottom ? dy : -dy)) * shape.aspect;
		if (Math.abs(byY - rect.width) > Math.abs(byX - rect.width)) wanted = byY;
		most = Math.min(most, roomY * shape.aspect);
	}
	// Whole pixels, and never one more than there is room for.
	const width = clamp(Math.round(wanted), min, Math.max(min, Math.floor(most)));
	const height = heightAt(width, shape);
	return contain(
		{ x: right ? fixedX : fixedX - width, y: bottom ? fixedY : fixedY - height, width, height },
		viewport
	);
}

/** `rect` made `delta` pixels wider (or narrower, if negative), its `fixed` corner staying. */
export function grow(
	rect: Rect,
	delta: number,
	fixed: Corner,
	viewport: Size,
	shape: MiniShape
): Rect {
	const handle = `${fixed.startsWith('t') ? 'b' : 't'}${fixed.endsWith('l') ? 'r' : 'l'}` as Corner;
	return resize(rect, handle, handle.endsWith('r') ? delta : -delta, 0, viewport, shape);
}

const isLength = (n: unknown): n is number => typeof n === 'number' && Number.isFinite(n) && n >= 0;

/** A saved box, if `value` is one. */
export function readBox(value: unknown): MiniBox | null {
	if (!value || typeof value !== 'object') return null;
	const { corner, dx, dy, size } = value as Record<string, unknown>;
	if (!CORNERS.includes(corner as Corner) || !isLength(dx) || !isLength(dy) || !isLength(size)) {
		return null;
	}
	return { corner: corner as Corner, dx, dy, size };
}
