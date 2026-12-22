import { describe, expect, it } from 'vitest';

import type { SourceMeta, SourceOutput } from '#lib/api/types.ts';
import { acceptsSource, getWidgetDefinition, startingSource } from './registry';

const meta = (id: string, output: SourceOutput = 'feed'): SourceMeta => ({
	id,
	name: id,
	description: '',
	fields: [],
	output
});
const sources = [
	meta('x_search'),
	meta('x_trends', 'list'),
	meta('demo'),
	meta('demo_list', 'list')
];

describe('sources of widget types', () => {
	it('offers List widgets only list sources, starting on the demo trends', () => {
		const list = getWidgetDefinition('list');
		expect(sources.filter((s) => acceptsSource(list, s)).map((s) => s.id)).toEqual([
			'x_trends',
			'demo_list'
		]);
		expect(startingSource(list, sources)?.id).toBe('demo_list');
		expect(startingSource(list, [meta('demo')])).toBeUndefined();
	});

	it('offers Feed widgets only feed sources, starting on their default', () => {
		const feed = getWidgetDefinition('feed');
		expect(sources.filter((s) => acceptsSource(feed, s)).map((s) => s.id)).toEqual([
			'x_search',
			'demo'
		]);
		expect(startingSource(feed, sources)?.id).toBe('demo');
		expect(startingSource(feed, [meta('x_search')])?.id).toBe('x_search');
	});

	it('offers nothing to a type without a feed', () => {
		expect(acceptsSource(undefined, meta('demo'))).toBe(false);
		expect(startingSource(undefined, sources)).toBeUndefined();
	});
});
