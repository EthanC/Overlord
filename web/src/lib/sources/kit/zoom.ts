// Geometry of the image viewer's zoom and pan (`ZoomableImage.svelte`). Pure, so it is
// unit-tested. Points and offsets are in CSS pixels, relative to the viewport's centre, where
// the image is centred.

export interface Size {
	width: number;
	height: number;
}

export interface Point {
	x: number;
	y: number;
}

/** Least a click zooms in, relative to the fitted size. */
export const MIN_ZOOM = 2;
/** Most a click, or the wheel, zooms in, relative to the fitted size. */
export const MAX_ZOOM = 8;
/** Zoom change per pixel of wheel movement, as an exponent: ~1.2x per mouse wheel notch. */
export const WHEEL_SENSITIVITY = 0.002;
/** Zoom levels closer than this to the fitted size snap to it. */
const SNAP = 0.02;

/** Scale at which `image` is as large as it can be inside `area`, up or down. */
export function fitScale(image: Size, area: Size): number {
	if (image.width <= 0 || image.height <= 0 || area.width <= 0 || area.height <= 0) return 1;
	return Math.min(area.width / image.width, area.height / image.height);
}

/**
 * Zoom a click gives, relative to the fitted size: the picture's own pixels (1:1), but at
 * least `MIN_ZOOM` and at most `MAX_ZOOM`.
 */
export function zoomScale(fit: number): number {
	if (!(fit > 0)) return MIN_ZOOM;
	return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, 1 / fit));
}

/** Pixels a wheel event moves, whatever its `deltaMode` (pixels, lines or pages). */
export function wheelPixels(event: Pick<WheelEvent, 'deltaY' | 'deltaMode'>, page: number): number {
	if (event.deltaMode === 1) return event.deltaY * 16;
	if (event.deltaMode === 2) return event.deltaY * page;
	return event.deltaY;
}

/**
 * Zoom level (relative to the fitted size) after the wheel moves `pixels`: up zooms in, down
 * out, between the fitted size and `MAX_ZOOM`.
 */
export function wheelZoom(level: number, pixels: number): number {
	const next = Math.min(MAX_ZOOM, Math.max(1, level * Math.exp(-pixels * WHEEL_SENSITIVITY)));
	return next < 1 + SNAP ? 1 : next;
}

/** `value` within ±`limit` (`+ 0` turns -0 into 0). */
const clamp = (value: number, limit: number) => Math.min(limit, Math.max(-limit, value)) + 0;

/**
 * Keeps a `scaled` image centred on a viewport axis where it fits, and otherwise no further
 * off centre than keeps its edges outside the viewport, so panning never shows a gap.
 */
export function clampOffset(offset: Point, scaled: Size, viewport: Size): Point {
	const limitX = Math.max(0, (scaled.width - viewport.width) / 2);
	const limitY = Math.max(0, (scaled.height - viewport.height) / 2);
	return { x: clamp(offset.x, limitX), y: clamp(offset.y, limitY) };
}

/**
 * Offset that keeps the picture's point under `pointer` where it is when the scale changes
 * from `from` to `to`.
 */
export function zoomAt(pointer: Point, offset: Point, from: number, to: number): Point {
	const ratio = to / from;
	return {
		x: pointer.x - (pointer.x - offset.x) * ratio,
		y: pointer.y - (pointer.y - offset.y) * ratio
	};
}
