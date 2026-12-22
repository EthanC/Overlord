import { describe, expect, it } from 'vitest';

import { relitAt } from './tally';

// The frame's own timing: on in 80 ms, held until 1280 ms, dark at 4000 ms.
const relit = (time: number) => relitAt(time, 80, 1280, 4000);

describe('relitAt', () => {
	it('lets an overlay that is still coming on go on', () => {
		expect(relit(0)).toBe(0);
		expect(relit(40)).toBe(40);
		expect(relit(80)).toBe(80);
	});

	it('starts the hold again while it holds', () => {
		expect(relit(81)).toBe(80);
		expect(relit(700)).toBe(80);
		expect(relit(1280)).toBe(80);
	});

	it('comes back on from the brightness a fading overlay has', () => {
		// Half faded: half way up the rise, so it is at full 40 ms later and never dips.
		expect(relit(1280 + 1360)).toBeCloseTo(40);
		// A quarter faded: three quarters up.
		expect(relit(1280 + 680)).toBeCloseTo(60);
		// Nearly dark: nearly from the start.
		expect(relit(3990)).toBeLessThan(1);
	});

	it('starts over once it is dark', () => {
		expect(relit(4000)).toBe(0);
		expect(relit(9000)).toBe(0);
	});

	it('never lands past the rise, so the hold always follows in full', () => {
		for (let time = 0; time <= 4200; time += 7) {
			const at = relit(time);
			expect(at).toBeGreaterThanOrEqual(0);
			expect(at).toBeLessThanOrEqual(80);
		}
	});

	it('starts over on a clock without a fade', () => {
		expect(relitAt(500, 80, 400, 400)).toBe(0);
	});
});
