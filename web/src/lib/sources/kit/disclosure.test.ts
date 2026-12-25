import { describe, expect, it } from 'vitest';

import { feedDisclosures, MAX_DISCLOSURE_LABEL, MAX_DISCLOSURES } from './disclosure';

describe('feedDisclosures', () => {
	it('reads disclosures in order, with their kinds', () => {
		expect(
			feedDisclosures([
				{ label: 'Made with AI', kind: 'ai' },
				{ label: 'Paid partnership', kind: 'paid' },
				{ label: 'Satire' }
			])
		).toEqual([
			{ label: 'Made with AI', kind: 'ai' },
			{ label: 'Paid partnership', kind: 'paid' },
			{ label: 'Satire', kind: 'other' }
		]);
	});

	it('has none without a list', () => {
		for (const value of [undefined, null, 'Made with AI', 7, { label: 'Made with AI' }, []]) {
			expect(feedDisclosures(value)).toEqual([]);
		}
	});

	it('drops what has no label or repeats one, and reads an unknown kind as other', () => {
		expect(
			feedDisclosures([
				null,
				'Satire',
				{},
				{ label: '  ' },
				{ label: 3 },
				{ label: ' Made\n with  AI ', kind: 'robot' },
				{ label: 'Made with AI', kind: 'ai' }
			])
		).toEqual([{ label: 'Made with AI', kind: 'other' }]);
	});

	it('cuts long labels and long lists short', () => {
		const labels = Array.from({ length: 9 }, (_, index) => ({ label: `${index}`.repeat(500) }));
		const shown = feedDisclosures(labels);
		expect(shown).toHaveLength(MAX_DISCLOSURES);
		expect(Array.from(shown[0]!.label)).toHaveLength(MAX_DISCLOSURE_LABEL);
		expect(shown[0]!.label.endsWith('…')).toBe(true);
	});
});
