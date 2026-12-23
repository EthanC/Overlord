import { describe, expect, it } from 'vitest';

import { sourceOptions } from './options';
import { getSourceDefinition } from './registry';
import type { SourceOption } from './types';

const OPTIONS: SourceOption[] = [
	{ key: 'highlight_matches', label: 'Highlight matching text', default: false },
	{ key: 'show_counts', label: 'Show counts', default: true }
];

describe('sourceOptions', () => {
	it('gives each option its default in a widget that has none saved', () => {
		expect(sourceOptions(OPTIONS, {})).toEqual({ highlight_matches: false, show_counts: true });
	});

	it('gives each option its saved value', () => {
		expect(sourceOptions(OPTIONS, { highlight_matches: true, show_counts: false })).toEqual({
			highlight_matches: true,
			show_counts: false
		});
	});

	it('takes a value that is no boolean for none, and knows only the options', () => {
		expect(
			sourceOptions(OPTIONS, { highlight_matches: 'yes', show_counts: null, notify: 'on' })
		).toEqual({ highlight_matches: false, show_counts: true });
		expect(sourceOptions([], { highlight_matches: true })).toEqual({});
	});
});

/** The keys of the options the source `id` gives a widget. */
const keys = (id: string) => getSourceDefinition(id).options.map((option) => option.key);

describe("the sources' options", () => {
	it('offers highlighting for a search only', () => {
		expect(keys('x_search')).toContain('highlight_matches');
		expect(keys('x_home')).not.toContain('highlight_matches');
		expect(keys('demo')).not.toContain('highlight_matches');
		expect(getSourceDefinition('no-such-source').options).toEqual([]);
	});

	it('offers stock cards, on at first, for the sources whose posts may name an asset', () => {
		for (const id of ['x_search', 'x_home', 'demo']) {
			const definition = getSourceDefinition(id);
			expect(keys(id)).toContain('stock_cards');
			expect(sourceOptions(definition.options, {}).stock_cards).toBe(true);
			expect(sourceOptions(definition.options, { stock_cards: false }).stock_cards).toBe(false);
		}
		expect(keys('x_trends')).not.toContain('stock_cards');
	});

	it("keeps every option off a widget type's own settings", () => {
		const taken = new Set(['notify', 'limit']);
		for (const id of ['x_search', 'x_home', 'x_trends', 'demo', 'demo_list']) {
			for (const option of getSourceDefinition(id).options) {
				expect(option.key).toMatch(/^[a-z][a-z0-9_]*$/);
				expect(taken.has(option.key)).toBe(false);
			}
		}
	});
});
