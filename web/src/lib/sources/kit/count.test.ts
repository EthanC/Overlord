import { describe, expect, it } from 'vitest';

import { countRoll } from './count';

describe('countRoll', () => {
	it('is nothing when the text stays the same', () => {
		expect(countRoll('34.1K', '34.1K', true)).toBeNull();
	});

	it('rolls only the characters that change', () => {
		expect(countRoll('1.2K', '1.3K', true)).toEqual({
			start: '1.',
			before: '2',
			after: '3',
			end: 'K',
			up: true
		});
		expect(countRoll('131', '128', false)).toEqual({
			start: '1',
			before: '31',
			after: '28',
			end: '',
			up: false
		});
	});

	it('rolls the whole text when its length changes', () => {
		expect(countRoll('999', '1K', true)).toEqual({
			start: '',
			before: '999',
			after: '1K',
			end: '',
			up: true
		});
	});
});
