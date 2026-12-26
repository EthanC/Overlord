import { describe, expect, it } from 'vitest';

import { volumeWheel } from './volume.ts';

const pixels = (deltaY: number) => ({ deltaY, deltaMode: 0 });

describe('volumeWheel', () => {
	it('takes a notch as one step, up for wheel up, in pixels or lines', () => {
		const steps = volumeWheel();
		expect(steps(pixels(-120), 800)).toBe(1);
		expect(steps(pixels(-100), 800)).toBe(1);
		expect(steps(pixels(100), 800)).toBe(-1);
		expect(steps({ deltaY: 3, deltaMode: 1 }, 800)).toBe(-1);
	});

	it('adds up small movements', () => {
		const steps = volumeWheel();
		expect([1, 2, 3, 4, 5].map(() => steps(pixels(-10), 800))).toEqual([0, 0, 0, 1, 0]);
	});

	it('starts over when the direction turns', () => {
		const steps = volumeWheel();
		expect(steps(pixels(-30), 800)).toBe(0);
		expect(steps(pixels(30), 800)).toBe(0);
		expect(steps(pixels(10), 800)).toBe(-1);
	});

	it('ignores sideways movement', () => {
		expect(volumeWheel()(pixels(0), 800)).toBe(0);
	});
});
