import { describe, expect, it } from 'vitest';

import {
	ARRIVAL_MS,
	arrivalDuration,
	shakeAnimation,
	speedFraction,
	speedPosition
} from './arrival';

describe('arrivalDuration', () => {
	it('keeps durations inside the range', () => {
		expect(arrivalDuration(450)).toBe(450);
		expect(arrivalDuration(10)).toBe(ARRIVAL_MS.min);
		expect(arrivalDuration(99_999)).toBe(ARRIVAL_MS.max);
	});

	it('falls back to the default for non-numbers', () => {
		for (const value of [undefined, 'slow', Number.NaN, null]) {
			expect(arrivalDuration(value)).toBe(ARRIVAL_MS.default);
		}
	});
});

describe('speedPosition', () => {
	it('puts the shortest duration (fastest) at the right end', () => {
		expect(speedPosition(ARRIVAL_MS.min)).toBe(ARRIVAL_MS.max);
		expect(speedPosition(ARRIVAL_MS.max)).toBe(ARRIVAL_MS.min);
	});

	it('is its own inverse', () => {
		expect(speedPosition(speedPosition(650))).toBe(650);
	});
});

describe('speedFraction', () => {
	it('runs from 0 (slowest) to 1 (fastest)', () => {
		expect(speedFraction(ARRIVAL_MS.max)).toBe(0);
		expect(speedFraction(ARRIVAL_MS.min)).toBe(1);
		expect(speedFraction((ARRIVAL_MS.min + ARRIVAL_MS.max) / 2)).toBeCloseTo(0.5);
	});

	it('clamps durations outside the range', () => {
		expect(speedFraction(0)).toBe(1);
		expect(speedFraction(99_999)).toBe(0);
	});
});

/** The widest sideways swing of `shakeAnimation(speed)`, in px. */
const reach = (speed: number) =>
	Math.max(
		...shakeAnimation(speed).keyframes.map((frame) =>
			Math.abs(Number(/translate\((-?[\d.]+)px/.exec(String(frame.transform))?.[1] ?? 0))
		)
	);

describe('shakeAnimation', () => {
	it('starts and ends at rest', () => {
		const { keyframes } = shakeAnimation(0.5);
		expect(keyframes.at(0)?.transform).toBe('none');
		expect(keyframes.at(-1)?.transform).toBe('none');
	});

	it('shakes harder and quicker the faster the speed', () => {
		expect(reach(0)).toBe(1);
		expect(reach(1)).toBe(6);
		expect(reach(0.5)).toBeGreaterThan(reach(0.2));
		expect(shakeAnimation(1).duration).toBeLessThan(shakeAnimation(0).duration);
	});

	it('clamps the speed', () => {
		expect(shakeAnimation(5)).toEqual(shakeAnimation(1));
		expect(shakeAnimation(-1)).toEqual(shakeAnimation(0));
	});
});
