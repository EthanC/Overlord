import { describe, expect, it } from 'vitest';

import { DEFAULT_ROW_ESTIMATE, RowHeights } from './proximity';

describe('RowHeights', () => {
	it('falls back to the default before any row is measured', () => {
		expect(new RowHeights().average).toBe(DEFAULT_ROW_ESTIMATE);
	});

	it('averages measured heights, rounded to a pixel', () => {
		const heights = new RowHeights();
		heights.add(60);
		heights.add(81);
		expect(heights.average).toBe(71);
	});

	it('ignores rows without a height', () => {
		const heights = new RowHeights();
		heights.add(0);
		heights.add(Number.NaN);
		heights.add(-5);
		expect(heights.average).toBe(DEFAULT_ROW_ESTIMATE);
		heights.add(50);
		expect(heights.average).toBe(50);
	});
});
