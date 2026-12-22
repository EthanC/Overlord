import { describe, expect, it } from 'vitest';

import { revealAmount } from './reveal';

describe('revealAmount', () => {
	const rect = { left: 100, top: 100, right: 106, bottom: 200 };

	it('is fully visible on the handle', () => {
		expect(revealAmount(rect, 103, 150)).toBe(1);
		expect(revealAmount(rect, 100, 100)).toBe(1);
	});

	it('fades with the distance to the nearest edge', () => {
		expect(revealAmount(rect, 130, 150, 48)).toBeCloseTo(0.5);
		expect(revealAmount(rect, 103, 76, 48)).toBeCloseTo(0.5);
		expect(revealAmount(rect, 130, 232, 50)).toBeCloseTo(0.2);
	});

	it('is hidden beyond the reveal distance', () => {
		expect(revealAmount(rect, 300, 150, 48)).toBe(0);
	});
});
