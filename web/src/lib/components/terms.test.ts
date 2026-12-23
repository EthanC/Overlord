import { describe, expect, it } from 'vitest';

import {
	addTerms,
	dropIndex,
	joinTerms,
	moveTerm,
	repeatedTerms,
	splitTerms,
	staysPut,
	type Box
} from './terms';

describe('splitTerms', () => {
	it('splits at spaces and commas outside quotes and brackets', () => {
		expect(splitTerms(' tokio, smol  "async std" ', 'any')).toEqual([
			'tokio',
			'smol',
			'"async std"'
		]);
		expect(splitTerms('rust (a OR b) -"follow back" lang:en', 'all')).toEqual([
			'rust',
			'(a OR b)',
			'-"follow back"',
			'lang:en'
		]);
		expect(splitTerms('“curly quotes” x', 'any')).toEqual(['"curly quotes"', 'x']);
		expect(splitTerms('"open quote', 'any')).toEqual(['"open quote"']);
		expect(splitTerms('  ', 'all')).toEqual([]);
	});

	it('drops what the field says already, as the server does', () => {
		expect(splitTerms('a OR b -c +d ""', 'any')).toEqual(['a', 'b', 'c', 'd']);
		expect(splitTerms('a AND b', 'all')).toEqual(['a', 'b']);
		expect(splitTerms('a AND b', 'any')).toEqual(['a', 'AND', 'b']);
	});

	it('groups terms joined by OR in an all field', () => {
		expect(splitTerms('x a OR b OR c y', 'all')).toEqual(['x', '(a OR b OR c)', 'y']);
		expect(splitTerms('OR a OR', 'all')).toEqual(['a']);
	});

	it('starts every term with the prefix', () => {
		expect(splitTerms('NASA, @esa -spacex', 'any', '@')).toEqual(['@NASA', '@esa', '@spacex']);
	});

	it('reads back what it joins', () => {
		for (const join of ['any', 'all'] as const) {
			const terms = ['rust', '"state of the art"', '(a OR b)', 'from:x'];
			expect(splitTerms(joinTerms(terms), join)).toEqual(terms);
		}
	});
});

describe('addTerms', () => {
	it('adds every term typed, without repeats', () => {
		expect(addTerms(['rust'], 'Rust async, tokio async', 'any')).toEqual([
			'rust',
			'async',
			'tokio'
		]);
		expect(addTerms(['a'], '   ', 'all')).toEqual(['a']);
		expect(addTerms(['@NASA'], 'nasa esa', 'any', '@')).toEqual(['@NASA', '@esa']);
	});
});

describe('repeatedTerms', () => {
	it('finds the terms of the list that are typed again', () => {
		const terms = ['rust', '"big dog"', 'tokio'];
		expect(repeatedTerms(terms, 'Tokio async, RUST', 'any')).toEqual([0, 2]);
		expect(repeatedTerms(terms, '“Big Dog”', 'any')).toEqual([1]);
		// A phrase's words are not the phrase, and a term typed twice is new once.
		expect(repeatedTerms(terms, 'dog async async', 'any')).toEqual([]);
		expect(repeatedTerms(terms, '  ', 'any')).toEqual([]);
	});

	it('compares terms as the field reads them', () => {
		expect(repeatedTerms(['@NASA', '@esa'], 'nasa spacex', 'any', '@')).toEqual([0]);
		expect(repeatedTerms(['tokio'], '-tokio', 'any')).toEqual([0]);
		expect(repeatedTerms(['tokio'], '-tokio', 'all')).toEqual([]);
		expect(repeatedTerms(['(a OR b)'], 'a OR b', 'all')).toEqual([0]);
	});

	it('names what addTerms leaves out', () => {
		const terms = ['rust', 'tokio'];
		const typed = 'smol Rust';
		expect(addTerms(terms, typed, 'any')).toEqual(['rust', 'tokio', 'smol']);
		expect(repeatedTerms(terms, typed, 'any')).toEqual([0]);
	});
});

describe('moveTerm', () => {
	const terms = ['a', 'b', 'c', 'd'];

	it('moves a term before an index', () => {
		expect(moveTerm(terms, 0, 2)).toEqual(['b', 'a', 'c', 'd']);
		expect(moveTerm(terms, 0, 4)).toEqual(['b', 'c', 'd', 'a']);
		expect(moveTerm(terms, 3, 0)).toEqual(['d', 'a', 'b', 'c']);
		expect(moveTerm(terms, 2, 1)).toEqual(['a', 'c', 'b', 'd']);
		expect(moveTerm(terms, 1, 1)).toEqual(terms);
		expect(moveTerm(terms, 1, 2)).toEqual(terms);
		expect(moveTerm(terms, 9, 0)).toEqual(terms);
	});

	it('knows when a drop changes nothing', () => {
		expect(staysPut(1, 1)).toBe(true);
		expect(staysPut(1, 2)).toBe(true);
		expect(staysPut(1, 0)).toBe(false);
		expect(staysPut(1, 3)).toBe(false);
	});
});

const box = (left: number, top: number): Box => ({ left, right: left + 40, top, bottom: top + 20 });

describe('dropIndex', () => {
	// Two rows: three terms, then two.
	const boxes = [box(0, 0), box(50, 0), box(100, 0), box(0, 30), box(50, 30)];

	it('finds the place in the row under the pointer', () => {
		expect(dropIndex(boxes, 5, 10)).toBe(0);
		expect(dropIndex(boxes, 30, 10)).toBe(1);
		expect(dropIndex(boxes, 75, 10)).toBe(2);
		expect(dropIndex(boxes, 200, 10)).toBe(3);
		expect(dropIndex(boxes, 5, 40)).toBe(3);
		expect(dropIndex(boxes, 200, 40)).toBe(5);
	});

	it('takes the nearest row when between or beyond rows', () => {
		expect(dropIndex(boxes, 200, -50)).toBe(3);
		expect(dropIndex(boxes, 5, 26)).toBe(3);
		expect(dropIndex(boxes, 200, 999)).toBe(5);
		expect(dropIndex([], 0, 0)).toBe(0);
	});
});
