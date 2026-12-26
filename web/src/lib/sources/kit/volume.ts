// The mouse wheel over the volume controls (`VolumeMenu.svelte`). Pure, so it is unit-tested.

import { wheelPixels } from './zoom.ts';

/** Percentage points of volume one step changes: the slider's step, and a notch of the wheel. */
export const VOLUME_STEP = 5;
/** Pixels of wheel movement that make a step: less than one notch gives in any browser. */
const STEP_PX = 40;

/**
 * Turns wheel events into steps of volume: 1 (up), -1 (down) or 0 for each. A notch is one step
 * however far the browser says it moved; a trackpad's small movements add up to steps.
 */
export function volumeWheel() {
	let moved = 0;
	return (event: Pick<WheelEvent, 'deltaY' | 'deltaMode'>, page: number): -1 | 0 | 1 => {
		const pixels = wheelPixels(event, page);
		// Turning back starts over, so it answers as quickly as it would from rest.
		moved = pixels * moved < 0 ? pixels : moved + pixels;
		if (Math.abs(moved) < STEP_PX) return 0;
		const step = moved < 0 ? 1 : -1;
		moved = 0;
		return step;
	};
}
