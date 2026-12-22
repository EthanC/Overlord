/** Pointer distance, in pixels, at which a resize handle starts to fade in. */
export const REVEAL_DISTANCE = 48;

interface Rect {
	left: number;
	top: number;
	right: number;
	bottom: number;
}

/**
 * How visible a resize handle should be for a pointer at (`x`, `y`): 1 on or
 * inside the handle, fading linearly to 0 at `distance` pixels away.
 */
export function revealAmount(rect: Rect, x: number, y: number, distance = REVEAL_DISTANCE): number {
	const dx = Math.max(rect.left - x, 0, x - rect.right);
	const dy = Math.max(rect.top - y, 0, y - rect.bottom);
	return Math.max(0, 1 - Math.hypot(dx, dy) / distance);
}
