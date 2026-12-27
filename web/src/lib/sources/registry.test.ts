import { describe, expect, it } from 'vitest';

import GenericItem from './GenericItem.svelte';
import { POST_ROW_HEIGHT } from './kit/row';
import { getSourceDefinition } from './registry';
import { DEFAULT_ROW_HEIGHT } from './types';

describe('getSourceDefinition', () => {
	it('gives a source its own renderer and row height', () => {
		const demo = getSourceDefinition('demo');
		expect(demo.item).not.toBe(GenericItem);
		expect(demo.rowHeight).toBe(POST_ROW_HEIGHT);
		expect(getSourceDefinition('x_search').rowHeight).toBe(POST_ROW_HEIGHT);
		expect(getSourceDefinition('x_home').rowHeight).toBe(POST_ROW_HEIGHT);
		expect(getSourceDefinition('github_activity').item).not.toBe(GenericItem);
		expect(getSourceDefinition('github_activity').linkTo).toBeTypeOf('function');
		expect(getSourceDefinition('x_search').linkTo).toBeUndefined();
	});

	it('falls back to the generic renderer and its row height', () => {
		const unknown = getSourceDefinition('no-such-source');
		expect(unknown.item).toBe(GenericItem);
		expect(unknown.rowHeight).toBe(DEFAULT_ROW_HEIGHT);
		expect(unknown.threads).toBe(false);
		// A list source has no item renderer of its own.
		expect(getSourceDefinition('x_trends').rowHeight).toBe(DEFAULT_ROW_HEIGHT);
	});
});
