// The dashboard's arrival animation: how feed widgets slide new items in.

/**
 * Range of the arrival animation's length, in ms. Shorter is faster. Must match
 * `ARRIVAL_MS_MIN` and `ARRIVAL_MS_MAX` in `server/src/models.rs`.
 */
export const ARRIVAL_MS = { min: 100, max: 2000, step: 50, default: 300 } as const;

/** `ms` as a usable duration: clamped to `ARRIVAL_MS`, or the default if it is not a number. */
export function arrivalDuration(ms: unknown): number {
	if (typeof ms !== 'number' || !Number.isFinite(ms)) return ARRIVAL_MS.default;
	return Math.min(ARRIVAL_MS.max, Math.max(ARRIVAL_MS.min, Math.round(ms)));
}

/**
 * The speed slider runs from slow (left) to fast (right), so its position is the
 * duration mirrored within the range. The mapping is its own inverse.
 */
export function speedPosition(msOrPosition: number): number {
	return ARRIVAL_MS.min + ARRIVAL_MS.max - msOrPosition;
}

/** How fast `ms` is within `ARRIVAL_MS`: 0 for the slowest, 1 for the fastest. */
export function speedFraction(ms: number): number {
	return (ARRIVAL_MS.max - arrivalDuration(ms)) / (ARRIVAL_MS.max - ARRIVAL_MS.min);
}

/** Swings of the shake, each smaller than the one before. */
const SHAKE_SWINGS = [1, -0.8, 0.6, -0.4, 0.2];

/**
 * A shake for the speed readout, more violent the faster `speed` (0 to 1) is: its swings grow
 * from 1 to 6 px (and tilt by up to 12°) with the square of the speed, and it gets quicker.
 * Transforms only, for `element.animate`.
 */
export function shakeAnimation(speed: number): { keyframes: Keyframe[]; duration: number } {
	const s = Math.min(1, Math.max(0, speed));
	const force = s * s;
	const x = 1 + 5 * force;
	const y = 2 * force;
	const turn = 12 * force;
	const keyframes: Keyframe[] = [
		{ transform: 'none' },
		...SHAKE_SWINGS.map((swing, i) => ({
			transform: `translate(${(swing * x).toFixed(2)}px, ${((i % 2 ? swing : -swing) * y).toFixed(2)}px) rotate(${(swing * turn).toFixed(2)}deg)`
		})),
		{ transform: 'none' }
	];
	return { keyframes, duration: Math.round(320 - 140 * s) };
}
